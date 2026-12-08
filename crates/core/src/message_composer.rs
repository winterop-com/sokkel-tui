//! MessageComposer, from sokkel-design `parts/message-composer`.
//!
//! Where a message to people is written, as at the foot of a team chat's channel: a box on the
//! field's ground with the formatting toolbar on top (its groups as its width has room for, the rest
//! behind More, Write and Preview at its end), the text that grows with what is typed, and a row
//! under it with add, the text style toggle, emoji and mention, the app's actions, and Send with an
//! optional schedule menu.
//!
//! In cells (sokkel-tui's reading, proposal c16; the spec's `cells` note says only the files and,
//! since sokkel-design e5af65b, that the mention list is the composer's):
//! - The box is drawn in box glyphs in its edge (`border-strong`, `ring` while anything in it has
//!   focus), rounded by `radius-composer`. Inside, from the top: the toolbar's row (while shown),
//!   the text (one row at least, 240 px read as 13 at most), the also-send row, the controls' row;
//!   the pads down (4, 8 and 6 px) are no rows, the pads across (6, 8 and 12 px) a column.
//! - An action is three columns, its glyph padded a column each side, a column apart (2 px rounds up
//!   to one): sokkel-tui's own letters and marks for the formats (B, I, U, S, a link, 1, a bullet,
//!   a backtick, a block) until glyphs.json holds them. A group rule is the box's `down` glyph in
//!   `border` with a column either side. The groups the row has no room for go behind More, a menu
//!   of the same formats; the code block's languages are its submenu, and the code block's own
//!   menu when it is pressed.
//! - From 448 px (53 columns) of its own width, Write and Preview are two extra-small buttons at the
//!   toolbar's end, the chosen one secondary; narrower, the one Preview action (`eye`), pressed while
//!   previewing.
//! - The preview is the message as a sent one is drawn: the draft through the
//!   [`crate::MarkdownView`] at the message scale, with the people the composer knows as mentions
//!   (its list's and those picked from its search), in the text's place and a column in, at least
//!   as tall as the text was and 384 px (21 rows) at most, scrolling past that. A draft with no
//!   text says `nothingToPreview` in `muted-foreground`.
//! - Add is the plus on `secondary`; Send the send arrow on `primary`, faint with no ground while
//!   nothing is written. With a schedule its chevron touches it, the chevron's edge (`primary-foreground`
//!   at 25 percent) the edge glyph in its first cell. Focus is the ring in the cells beside a
//!   control (a joined half in its own pad cells); without color, reverse video.
//! - A format pressed with no selection (a terminal composer has none) puts its marks in at the
//!   caret and the caret between them; a list's mark goes at the start of the caret's line; the code
//!   block's fence goes on lines of its own. Focus goes back to the text, to type in them.
//!
//! Keys (the spec's `keyboard`): Enter sends while the text holds something; the line feed
//! (Ctrl+J) breaks the line, a terminal not reporting Shift with Enter. Enter or Space presses an
//! action. Tab and Shift+Tab move through the toolbar, the text, the also-send box and the row, and
//! hand on past the ends ([`MessageEvent::Ignored`]). A menu or the emoji picker over the composer
//! takes the keys while open, Escape closing it. The focused control's name is said in the status
//! line ([`MessageComposer::tip`]).
//!
//! Files ([`MessageComposer::attach_files`], the spec's `attach`): add asks the app for its file
//! picker ([`MessageEvent::PickFiles`]; a terminal has no platform picker, so the app opens its own,
//! a path prompt or a file tree, and hands the files to [`MessageState::add_files`]). The files
//! held stand between the text and the also-send row, a row each 12 px in (a column): the name in
//! the body role, its type from its name's end and its size (`PNG, 24 KB`) in `muted-foreground`
//! at the help role, then the remove (`x`, the attachment list's `remove` word its name), a stop
//! of its own; the attachment list's thumbnail and file mark have no cell form and are left out.
//! Its 8 px above the next is no row. A paste of nothing but paths of files that exist (what a
//! terminal types when files are dragged onto it: one per line or apart by spaces, shell-escaped
//! or quoted, `file://` too) holds them in place of the text ([`MessageComposer::paste`]). Send is
//! open with files alone and hands them on with the text ([`MessageEvent::Send`]), letting them go;
//! a change to them is heard as [`MessageEvent::Files`]. A terminal reports no drag over it, so
//! the `over` state (the ring and the primary wash while files are dragged over) is not drawn (the
//! spec's `cells` note, as proposal c21 read it).
//!
//! Mentions ([`MessageComposer::mentions`]): the people suggested at the caret as an `@` is typed
//! or mention is pressed (an `@` put in, a space before it unless one is there), the
//! [`crate::mention_list`] the composer shares, drawn over everything by
//! [`MessageComposer::render_layer`]. While it is open it takes Down, Up, Home, End, Enter, Tab
//! and Escape; Enter picks and never sends. Not while previewing.
//!
//! Previewing ([`ComposerMode::Preview`]): nothing is typed, pasted or put in. The formats, the
//! emoji picker and the composer's own mention are shut, as on the web; Write (or the Preview
//! action again) goes back to the text, as do hiding the toolbar and sending. With focus on the
//! preview, Up, Down, PageUp, PageDown, Home, End and Space scroll it, and Tab steps through its
//! links and code blocks' copies before going on ([`MessageState::preview`] keeps its scroll and
//! its focus); Enter follows the link or copies, heard as [`MessageEvent::Preview`], and never
//! sends. The wheel scrolls it; a press on a link or a copy acts on it.
//!
//! Left out for now: touch typing. Math in the preview is the markdown view's (its source, a cell
//! draws no formula).

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::chat::{self, Draft, Face, Ring, legible};
use crate::emoji_picker::{EmojiPicker, PickerEvent, PickerState};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::markdown_tree::MarkdownTree;
use crate::markdown_view::{MarkdownEvent, MarkdownState, MarkdownView, MarkdownWords};
use crate::mention_list::{MentionState, Mentions, Took};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{Item, PopupRow};
use crate::text::TextRole;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, StatefulWidget, Widget};

/// The text's most rows (240 px), the preview's (384 px).
pub const TEXT_MAX_ROWS: u16 = 13;
const PREVIEW_MAX_ROWS: u16 = 21;
/// The composer's own width from which Write and Preview are a segmented choice (`previewFrom`).
const PREVIEW_FROM_PX: f64 = 448.0;
/// An action's columns.
const ACTION_COLS: u16 = 3;

/// A format the toolbar offers (`format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageFormat {
    Bold,
    Italic,
    Underline,
    Strike,
    Link,
    Ordered,
    Bullets,
    Code,
    CodeBlock,
}

impl MessageFormat {
    /// Every format, in the toolbar's order.
    pub const ALL: [MessageFormat; 9] = [
        MessageFormat::Bold,
        MessageFormat::Italic,
        MessageFormat::Underline,
        MessageFormat::Strike,
        MessageFormat::Link,
        MessageFormat::Ordered,
        MessageFormat::Bullets,
        MessageFormat::Code,
        MessageFormat::CodeBlock,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|&f| f == self).unwrap_or(0)
    }

    /// Its group on the toolbar: the text's marks, the link and lists, code.
    fn group(self) -> usize {
        match self {
            MessageFormat::Bold | MessageFormat::Italic | MessageFormat::Underline | MessageFormat::Strike => 0,
            MessageFormat::Link | MessageFormat::Ordered | MessageFormat::Bullets => 1,
            MessageFormat::Code | MessageFormat::CodeBlock => 2,
        }
    }
}

/// A language the code block menu lists: its label, and its fence name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLanguage {
    pub id: String,
    pub label: String,
}

impl CodeLanguage {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> CodeLanguage {
        CodeLanguage {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// A time the send menu offers (`schedule`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleTime {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
}

impl ScheduleTime {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ScheduleTime {
        ScheduleTime {
            id: id.into(),
            label: label.into(),
            detail: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// A file held to send (`files`): its name, its size in bytes and, where it came from a path,
/// the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageFile {
    pub name: String,
    pub size: u64,
    pub path: Option<String>,
}

impl MessageFile {
    pub fn new(name: impl Into<String>, size: u64) -> MessageFile {
        MessageFile {
            name: name.into(),
            size,
            path: None,
        }
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Its type, from its name's end, upper case: `PNG`; none for a name without one.
    pub fn kind(&self) -> Option<String> {
        let (stem, ext) = self.name.rsplit_once('.')?;
        (!stem.is_empty() && !ext.is_empty() && !ext.contains(' ')).then(|| ext.to_uppercase())
    }

    /// Its size as the attachment list says it: `512 B`, `24 KB`, `1.5 MB`.
    pub fn size_words(&self) -> String {
        let b = self.size as f64;
        if self.size < 1024 {
            format!("{} B", self.size)
        } else if b < 1024.0 * 1024.0 {
            format!("{} KB", (b / 1024.0).round())
        } else if b < 1024.0 * 1024.0 * 1024.0 {
            format!("{:.1} MB", b / 1024.0 / 1024.0).replace(".0 ", " ")
        } else {
            format!("{:.1} GB", b / 1024.0 / 1024.0 / 1024.0).replace(".0 ", " ")
        }
    }

    /// Its type and size: `PNG, 24 KB`.
    pub fn detail(&self) -> String {
        match self.kind() {
            Some(k) => format!("{k}, {}", self.size_words()),
            None => self.size_words(),
        }
    }

    /// The files a paste stands for: every word of it a path to a file that exists (one per line
    /// or apart by spaces, shell-escaped or quoted, `file://` or `~/` too); none where any word is
    /// not, or the paste is empty.
    pub fn from_paste(words: &str) -> Option<Vec<MessageFile>> {
        let mut out = Vec::new();
        for word in shell_words(words) {
            let path = word.strip_prefix("file://").unwrap_or(&word);
            let path = match path.strip_prefix("~/") {
                Some(rest) => format!("{}/{rest}", std::env::var("HOME").ok()?),
                None => path.to_string(),
            };
            let p = std::path::Path::new(&path);
            if !p.is_absolute() {
                return None;
            }
            let meta = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
            let name = p.file_name()?.to_string_lossy().into_owned();
            out.push(MessageFile::new(name, meta.len()).path(path));
        }
        (!out.is_empty()).then_some(out)
    }
}

/// A paste's words as a shell reads them: apart by spaces and newlines, a backslash keeping the
/// character after it, quotes keeping what is between them.
fn shell_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\\') => {
                if let Some(n) = chars.next() {
                    word.push(n);
                }
                started = true;
            }
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                started = false;
            }
            (None, c) => word.push(c),
        }
    }
    if started || !word.is_empty() {
        out.push(word);
    }
    out
}

/// Write or preview (`mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComposerMode {
    #[default]
    Write,
    Preview,
}

/// The composer's words, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageWords {
    pub placeholder: String,
    pub send: String,
    pub send_later: String,
    pub custom_time: String,
    pub also_send: String,
    pub attach: String,
    pub formatting: String,
    pub emoji: String,
    pub mention: String,
    pub more: String,
    pub more_formatting: String,
    pub mode: String,
    pub write: String,
    pub preview: String,
    pub nothing_to_preview: String,
    pub code_language: String,
    pub plain_text: String,
    /// A held file's remove, `{name}` written in (the attachment list's `remove`).
    pub remove: String,
    /// The formats' names, in [`MessageFormat::ALL`]'s order.
    pub formats: [String; 9],
    /// The words the preview's markdown says (`words.markdown`): its callouts' titles, a code
    /// block's copy.
    pub markdown: MarkdownWords,
}

impl Default for MessageWords {
    fn default() -> MessageWords {
        MessageWords {
            placeholder: "Message".into(),
            send: "Send".into(),
            send_later: "Schedule for later".into(),
            custom_time: "Custom time".into(),
            also_send: "Also send to".into(),
            attach: "Attach".into(),
            formatting: "Show or hide formatting".into(),
            emoji: "Emoji".into(),
            mention: "Mention someone".into(),
            more: "More".into(),
            more_formatting: "More formatting".into(),
            mode: "Write or preview".into(),
            write: "Write".into(),
            preview: "Preview".into(),
            nothing_to_preview: "Nothing to preview".into(),
            code_language: "Language".into(),
            plain_text: "Plain text".into(),
            remove: "Remove {name}".into(),
            formats: [
                "Bold".into(),
                "Italic".into(),
                "Underline".into(),
                "Strikethrough".into(),
                "Link".into(),
                "Numbered list".into(),
                "Bulleted list".into(),
                "Code".into(),
                "Code block".into(),
            ],
            markdown: MarkdownWords::default(),
        }
    }
}

impl MessageWords {
    /// A word by its message id (`messageComposer.nothingToPreview` and the rest); the
    /// suggestions' words are the mention list's ([`crate::MentionWords::by_id`]).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        let key = id.strip_prefix("messageComposer.")?;
        if let Some(f) = key.strip_prefix("format.") {
            let keys = [
                "bold",
                "italic",
                "underline",
                "strike",
                "link",
                "ordered",
                "bullets",
                "code",
                "codeBlock",
            ];
            let i = keys.iter().position(|k| *k == f)?;
            return Some(&self.formats[i]);
        }
        Some(match key {
            "placeholder" => &self.placeholder,
            "send" => &self.send,
            "sendLater" => &self.send_later,
            "customTime" => &self.custom_time,
            "alsoSend" => &self.also_send,
            "attach" => &self.attach,
            "formatting" => &self.formatting,
            "emoji" => &self.emoji,
            "mention" => &self.mention,
            "more" => &self.more,
            "moreFormatting" => &self.more_formatting,
            "mode" => &self.mode,
            "write" => &self.write,
            "preview" => &self.preview,
            "nothingToPreview" => &self.nothing_to_preview,
            "codeLanguage" => &self.code_language,
            "plainText" => &self.plain_text,
            _ => return None,
        })
    }
}

/// One stop of the composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageStop {
    Format(MessageFormat),
    MoreFormatting,
    Write,
    Preview,
    /// The one Preview action, in a narrow composer.
    PreviewAction,
    #[default]
    Text,
    /// A held file's remove, by its place.
    File(usize),
    AlsoSend,
    Add,
    TextStyle,
    Emoji,
    Mention,
    /// The app's actions: their keys are the app's.
    Actions,
    More,
    Send,
    Chevron,
}

/// The composer's menus and its emoji picker, one open at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageMenu {
    MoreFormatting,
    CodeBlock,
    Schedule,
    Emoji,
}

/// What a key or the pointer did to the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageEvent {
    /// Not the composer's: Tab past its ends, a key one of the app's actions answers.
    Ignored,
    Moved,
    /// The text changed (`onValueChange`).
    ValueChange,
    /// Enter or Send with something written or files held (`onSend`), the text and the files with
    /// it; the files are let go, the app clears the text ([`MessageState::clear`]).
    Send(String, Vec<MessageFile>),
    /// A time chosen from the send menu (`onSchedule`), by its id.
    Schedule(String),
    /// The chevron with no schedule, or Custom time (`onSendLater`).
    SendLater,
    /// Add pressed (`onAttach`).
    Attach,
    /// Add pressed with [`MessageComposer::attach_files`]: the app opens its file picker and
    /// hands what is picked to [`MessageState::add_files`].
    PickFiles,
    /// The files held changed (`onFilesChange`): one removed, or a paste of paths held.
    Files(Vec<MessageFile>),
    /// Emoji pressed with the app answering it (`onEmoji`).
    Emoji,
    /// Mention pressed with the app answering it (`onMention`).
    Mention,
    /// More pressed (`onMore`).
    More,
    /// The also-send box turned (`onAlsoSendChange`).
    AlsoSend(bool),
    /// Write or Preview chosen (`onModeChange`).
    Mode(ComposerMode),
    /// A link followed, or a code block's copy pressed, in the preview: the markdown view's
    /// event, for the app to answer.
    Preview(MarkdownEvent),
    /// The toolbar shown or hidden.
    Formatting(bool),
    /// A menu or the picker opened, or closed (focus back on its control).
    Opened(MessageMenu),
    Closed,
}

/// What lives between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageState {
    draft: Draft,
    files: Vec<MessageFile>,
    pub focus: MessageStop,
    pub mode: ComposerMode,
    /// The toolbar is shown (`defaultFormatting`).
    pub formatting: bool,
    /// The also-send box is checked (`alsoSend`).
    pub also_send: bool,
    pub open: Option<MessageMenu>,
    pub menu: MenuState,
    pub picker: PickerState,
    pub hover: Option<MessageStop>,
    /// Focus was reached by the keyboard: the ring shows.
    pub keyboard: bool,
    stops: Vec<(MessageStop, Rect)>,
    hidden: Vec<MessageFormat>,
    cursor_at: Option<Position>,
    actions: Option<Rect>,
    text_rows: u16,
    /// The mention list's query, choice and place.
    pub mentions: MentionState,
    /// The preview's scroll and the stop in it with focus, while previewing.
    pub preview: MarkdownState,
}

impl Default for MessageState {
    fn default() -> MessageState {
        MessageState {
            draft: Draft::default(),
            files: Vec::new(),
            focus: MessageStop::Text,
            mode: ComposerMode::Write,
            formatting: true,
            also_send: false,
            open: None,
            menu: MenuState::default(),
            picker: PickerState::default(),
            hover: None,
            keyboard: false,
            stops: Vec::new(),
            hidden: Vec::new(),
            cursor_at: None,
            actions: None,
            text_rows: 1,
            mentions: MentionState::default(),
            preview: MarkdownState::default(),
        }
    }
}

impl MessageState {
    pub fn new(value: impl Into<String>) -> MessageState {
        MessageState {
            draft: Draft::new(value),
            ..MessageState::default()
        }
    }

    pub fn value(&self) -> &str {
        &self.draft.value
    }

    pub fn set_value(&mut self, value: impl Into<String>) {
        self.draft.set(value);
    }

    pub fn clear(&mut self) {
        self.draft.set("");
    }

    pub fn cursor(&self) -> usize {
        self.draft.cursor
    }

    /// The files held to send (`files`).
    pub fn files(&self) -> &[MessageFile] {
        &self.files
    }

    /// Hold these files in place of those held: the app's own, a draft kept per conversation.
    pub fn set_files(&mut self, files: impl IntoIterator<Item = MessageFile>) {
        self.files = files.into_iter().collect();
    }

    /// Hold these files too: what the app's file picker picked.
    pub fn add_files(&mut self, files: impl IntoIterator<Item = MessageFile>) {
        self.files.extend(files);
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// Where the app draws its actions, from the last frame.
    pub fn actions_area(&self) -> Option<Rect> {
        self.actions
    }

    /// Where each stop was last drawn.
    pub fn stops(&self) -> &[(MessageStop, Rect)] {
        &self.stops
    }

    fn rect(&self, s: MessageStop) -> Option<Rect> {
        self.stops.iter().find(|(k, _)| *k == s).map(|(_, r)| *r)
    }
}

/// Where the emoji button's pick comes from.
#[derive(Debug, Clone)]
enum EmojiSource<'a> {
    None,
    App,
    Picker(Box<EmojiPicker<'a>>),
}

/// A message composer. Build it each frame; draw it with its [`MessageState`], and its open menu
/// or picker over everything with [`MessageComposer::render_layer`].
#[derive(Debug, Clone)]
pub struct MessageComposer<'a> {
    look: &'a Look,
    attach: bool,
    attach_files: bool,
    emoji: EmojiSource<'a>,
    mention: Option<bool>,
    mentions: Option<Mentions>,
    actions: u16,
    more: bool,
    schedule: Vec<ScheduleTime>,
    send_later: bool,
    also_send_to: Option<String>,
    preview: bool,
    math: bool,
    formats: Vec<MessageFormat>,
    languages: Vec<CodeLanguage>,
    disabled: bool,
    focused: bool,
    words: MessageWords,
}

impl<'a> MessageComposer<'a> {
    pub fn new(look: &'a Look) -> MessageComposer<'a> {
        MessageComposer {
            look,
            attach: false,
            attach_files: false,
            emoji: EmojiSource::None,
            mention: None,
            mentions: None,
            actions: 0,
            more: false,
            schedule: Vec::new(),
            send_later: false,
            also_send_to: None,
            preview: true,
            math: true,
            formats: MessageFormat::ALL.to_vec(),
            languages: Vec::new(),
            disabled: false,
            focused: false,
            words: MessageWords::default(),
        }
    }

    /// Offers add, which the app answers itself (`onAttach`): [`MessageEvent::Attach`].
    pub fn attach(mut self, on: bool) -> Self {
        self.attach = on;
        self
    }

    /// Offers add, which asks for the file picker, and holds the files picked or pasted until they
    /// are sent (`attach`): [`MessageEvent::PickFiles`].
    pub fn attach_files(mut self, on: bool) -> Self {
        self.attach_files = on;
        if on {
            self.attach = true;
        }
        self
    }

    /// Offers emoji with this picker over the composer, its pick going in at the caret
    /// (`emojiPicker`).
    pub fn emoji_picker(mut self, picker: EmojiPicker<'a>) -> Self {
        self.emoji = EmojiSource::Picker(Box::new(picker.framed(true)));
        self
    }

    /// Offers emoji, which the app answers (`onEmoji`).
    pub fn on_emoji(mut self, on: bool) -> Self {
        self.emoji = if on { EmojiSource::App } else { EmojiSource::None };
        self
    }

    /// Offers mention, which puts an @ in at the caret (`mentions`).
    pub fn mention(mut self, on: bool) -> Self {
        self.mention = on.then_some(false);
        self
    }

    /// Suggests people at the caret as an `@` is typed or mention is pressed (`mentions`), drawn
    /// by [`MessageComposer::render_layer`]; offers mention.
    pub fn mentions(mut self, mentions: Mentions) -> Self {
        self.mentions = Some(mentions);
        self.mention = Some(false);
        self
    }

    /// Offers mention, which the app answers (`onMention`).
    pub fn on_mention(mut self, on: bool) -> Self {
        self.mention = on.then_some(true);
        self
    }

    /// Room for the app's actions after mention, in columns; it draws them in
    /// [`MessageState::actions_area`].
    pub fn actions(mut self, columns: u16) -> Self {
        self.actions = columns;
        self
    }

    /// Offers More after the actions (`onMore`).
    pub fn more(mut self, on: bool) -> Self {
        self.more = on;
        self
    }

    /// The times the send menu offers (`schedule`); the chevron beside Send opens them.
    pub fn schedule(mut self, times: impl IntoIterator<Item = ScheduleTime>) -> Self {
        self.schedule = times.into_iter().collect();
        self
    }

    /// Offers the chevron (`onSendLater`): with a schedule, Custom time last in its menu.
    pub fn send_later(mut self, on: bool) -> Self {
        self.send_later = on;
        self
    }

    /// Where a thread reply can be sent as well (`alsoSendTo`): the channel's name and mark.
    pub fn also_send_to(mut self, channel: impl Into<String>) -> Self {
        self.also_send_to = Some(channel.into());
        self
    }

    /// Offers Write and Preview (`preview`), on by default.
    pub fn preview(mut self, on: bool) -> Self {
        self.preview = on;
        self
    }

    /// Reads LaTeX math in the preview (`math`), on by default; off, every `$` is a dollar.
    pub fn math(mut self, on: bool) -> Self {
        self.math = on;
        self
    }

    /// The formats the toolbar offers, in order (`format`).
    pub fn formats(mut self, formats: impl IntoIterator<Item = MessageFormat>) -> Self {
        self.formats = formats.into_iter().collect();
        self
    }

    /// The languages the code block menu lists after Plain text (`codeLanguages`).
    pub fn code_languages(mut self, languages: impl IntoIterator<Item = CodeLanguage>) -> Self {
        self.languages = languages.into_iter().collect();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Focus is inside the box (`within`).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn words(mut self, words: MessageWords) -> Self {
        self.words = words;
        self
    }

    fn has_chevron(&self) -> bool {
        !self.schedule.is_empty() || self.send_later
    }

    fn has_emoji(&self) -> bool {
        !matches!(self.emoji, EmojiSource::None)
    }

    fn previewing(&self, state: &MessageState) -> bool {
        self.preview && state.mode == ComposerMode::Preview
    }

    fn segmented(width: u16) -> bool {
        width as f64 * crate::cells::PX_PER_COL >= PREVIEW_FROM_PX
    }

    /// The mode's columns at the toolbar's end.
    fn mode_width(&self, width: u16) -> u16 {
        if !self.preview {
            0
        } else if Self::segmented(width) {
            self.mode_button(ComposerMode::Write, &MessageState::default()).width()
                + 1
                + self
                    .mode_button(ComposerMode::Preview, &MessageState::default())
                    .width()
        } else {
            ACTION_COLS
        }
    }

    fn mode_button(&self, mode: ComposerMode, state: &MessageState) -> Button<'a> {
        let words = match mode {
            ComposerMode::Write => self.words.write.clone(),
            ComposerMode::Preview => self.words.preview.clone(),
        };
        let stop = match mode {
            ComposerMode::Write => MessageStop::Write,
            ComposerMode::Preview => MessageStop::Preview,
        };
        let chosen = state.mode == mode;
        Button::new(self.look, words)
            .size(ButtonSize::Xs)
            .variant(if chosen {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            })
            .focused(state.keyboard && self.focused && state.focus == stop)
            .hovered(state.hover == Some(stop))
            .disabled(self.disabled)
    }

    /// The groups the toolbar shows in `room` columns, and those behind More.
    fn fit(&self, room: u16) -> (Vec<Vec<MessageFormat>>, Vec<MessageFormat>) {
        let mut groups: Vec<Vec<MessageFormat>> = Vec::new();
        for &f in &self.formats {
            match groups.last_mut() {
                Some(g) if g[0].group() == f.group() => g.push(f),
                _ => groups.push(vec![f]),
            }
        }
        let width = |gs: &[Vec<MessageFormat>]| -> u16 {
            let actions: u16 = gs.iter().map(|g| g.len() as u16 * (ACTION_COLS + 1) - 1).sum();
            actions + 3 * gs.len().saturating_sub(1) as u16
        };
        if width(&groups) <= room {
            return (groups, Vec::new());
        }
        let room = room.saturating_sub(ACTION_COLS + 3);
        let mut k = groups.len();
        while k > 0 && width(&groups[..k]) > room {
            k -= 1;
        }
        let hidden = groups[k..].iter().flatten().copied().collect();
        groups.truncate(k);
        (groups, hidden)
    }

    /// The text's rows while writing, at `width` columns.
    fn text_rows(&self, state: &MessageState, width: u16) -> u16 {
        state.draft.rows(width.saturating_sub(4), 1, TEXT_MAX_ROWS)
    }

    /// The draft read as markdown, for the preview.
    fn preview_tree(state: &MessageState) -> MarkdownTree {
        MarkdownTree::parse(&state.draft.value)
    }

    /// The preview: the draft as a sent message is drawn, the people the composer knows as
    /// mentions (no stops of their own: following a person is the sent message's).
    fn preview_view<'t>(&'t self, tree: &'t MarkdownTree, state: &MessageState) -> MarkdownView<'t> {
        let people = self
            .mentions
            .as_ref()
            .map(|m| m.known(&state.mentions))
            .unwrap_or_default();
        MarkdownView::new(self.look, tree)
            .mentions(people, None, false)
            .math(self.math)
            .words(self.words.markdown.clone())
    }

    /// The preview's rows at `width` columns: at least the text's, at most 384 px, one for the
    /// empty draft's words.
    fn preview_rows(&self, state: &MessageState, width: u16) -> u16 {
        let n = if state.draft.is_blank() {
            1
        } else {
            let tree = Self::preview_tree(state);
            self.preview_view(&tree, state)
                .height(&state.preview, width.saturating_sub(4).max(1))
        };
        n.clamp(state.text_rows.max(1), PREVIEW_MAX_ROWS)
    }

    /// Switch to `mode`: the preview opens at its top with no focus in it.
    fn set_mode(state: &mut MessageState, mode: ComposerMode) {
        if mode == ComposerMode::Preview && state.mode != mode {
            state.preview = MarkdownState::default();
        }
        state.mode = mode;
    }

    /// A key or a press in the preview, as the composer says it.
    fn preview_event(ev: MarkdownEvent) -> MessageEvent {
        match ev {
            MarkdownEvent::Ignored => MessageEvent::Ignored,
            MarkdownEvent::Moved => MessageEvent::Moved,
            ev => MessageEvent::Preview(ev),
        }
    }

    /// Its rows at `width` columns.
    pub fn height(&self, width: u16, state: &MessageState) -> u16 {
        let body = if self.previewing(state) {
            self.preview_rows(state, width)
        } else {
            self.text_rows(state, width)
        };
        2 + u16::from(state.formatting) + body + self.file_rows(state) + u16::from(self.also_send_to.is_some()) + 1
    }

    /// The rows the files held take: one each, with [`MessageComposer::attach_files`].
    fn file_rows(&self, state: &MessageState) -> u16 {
        if self.attach_files { state.files.len() as u16 } else { 0 }
    }

    /// Nothing to send: no text but spaces, and no files held.
    fn empty(&self, state: &MessageState) -> bool {
        state.draft.is_blank() && (!self.attach_files || state.files.is_empty())
    }

    /// The stops left shut: every one while disabled; while previewing, the formats and what puts
    /// words in the text (the emoji picker, the composer's own mention), as on the web.
    fn shut(&self, s: MessageStop, state: &MessageState) -> bool {
        self.disabled
            || (self.previewing(state)
                && match s {
                    MessageStop::Format(_) | MessageStop::MoreFormatting => true,
                    MessageStop::Emoji => matches!(self.emoji, EmojiSource::Picker(_)),
                    MessageStop::Mention => self.mention == Some(false),
                    _ => false,
                })
    }

    /// A stop's name, for the status line.
    pub fn name(&self, s: MessageStop) -> Option<String> {
        let w = &self.words;
        Some(match s {
            MessageStop::Format(f) => w.formats[f.index()].clone(),
            MessageStop::MoreFormatting => w.more_formatting.clone(),
            MessageStop::Write => w.write.clone(),
            MessageStop::Preview | MessageStop::PreviewAction => w.preview.clone(),
            MessageStop::AlsoSend => format!("{} {}", w.also_send, self.also_send_to.as_deref().unwrap_or("")),
            MessageStop::Add => w.attach.clone(),
            MessageStop::File(_) => w.remove.replace("{name}", "").trim_end().to_string(),
            MessageStop::TextStyle => w.formatting.clone(),
            MessageStop::Emoji => w.emoji.clone(),
            MessageStop::Mention => w.mention.clone(),
            MessageStop::More => w.more.clone(),
            MessageStop::Send => w.send.clone(),
            MessageStop::Chevron => w.send_later.clone(),
            MessageStop::Text | MessageStop::Actions => return None,
        })
    }

    pub fn tip(&self, state: &MessageState) -> Option<String> {
        if state.open == Some(MessageMenu::Emoji)
            && let EmojiSource::Picker(p) = &self.emoji
        {
            return p.tip(&state.picker);
        }
        if !self.focused || state.open.is_some() {
            return None;
        }
        if let MessageStop::File(i) = state.focus {
            let f = state.files.get(i)?;
            return Some(self.words.remove.replace("{name}", &f.name));
        }
        if state.focus == MessageStop::Text && self.previewing(state) {
            if state.draft.is_blank() {
                return None;
            }
            let tree = Self::preview_tree(state);
            return self.preview_view(&tree, state).tip(&state.preview);
        }
        if state.focus == MessageStop::Text
            && let Some(m) = &self.mentions
            && let Some(tip) = m.tip(&state.mentions)
        {
            return Some(tip);
        }
        self.name(state.focus)
    }

    /// A format's marks put in at the caret.
    fn apply(&self, state: &mut MessageState, f: MessageFormat, fence: Option<&str>) {
        let d = &mut state.draft;
        let wrap = |d: &mut Draft, open: &str, close: &str| {
            d.insert(&format!("{open}{close}"));
            d.cursor -= close.len();
        };
        match f {
            MessageFormat::Bold => wrap(d, "**", "**"),
            MessageFormat::Italic => wrap(d, "_", "_"),
            MessageFormat::Underline => wrap(d, "__", "__"),
            MessageFormat::Strike => wrap(d, "~~", "~~"),
            MessageFormat::Code => wrap(d, "`", "`"),
            MessageFormat::Link => {
                d.insert("[](https://)");
                d.cursor -= "](https://)".len();
            }
            MessageFormat::Ordered | MessageFormat::Bullets => {
                let mark = if f == MessageFormat::Ordered { "1. " } else { "- " };
                let start = d.value[..d.cursor].rfind('\n').map_or(0, |i| i + 1);
                d.value.insert_str(start, mark);
                d.cursor += mark.len();
            }
            MessageFormat::CodeBlock => {
                let lead = if d.cursor > 0 && !d.value[..d.cursor].ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                let open = format!("{lead}```{}\n", fence.unwrap_or(""));
                d.insert(&format!("{open}\n```"));
                d.cursor -= "\n```".len();
            }
        }
        state.focus = MessageStop::Text;
    }

    /// The open menu, and what each of its rows (and its submenu's) stands for.
    #[allow(clippy::type_complexity)]
    fn open_menu(&self, state: &MessageState) -> Option<(DropdownMenu<'a>, Vec<MenuRow>, Vec<MenuRow>, usize)> {
        let look = self.look;
        let glyphs = look.glyphs();
        let lang_rows = |rows: &mut Vec<PopupRow>, map: &mut Vec<MenuRow>| {
            rows.push(PopupRow::Label(self.words.code_language.clone()));
            map.push(MenuRow::Other);
            rows.push(Item::new(self.words.plain_text.clone()).into());
            map.push(MenuRow::Fence(String::new()));
            for l in &self.languages {
                rows.push(Item::new(l.label.clone()).detail(l.id.clone()).into());
                map.push(MenuRow::Fence(l.id.clone()));
            }
        };
        let (mut rows, mut map) = (Vec::new(), Vec::new());
        match state.open? {
            MessageMenu::CodeBlock => lang_rows(&mut rows, &mut map),
            MessageMenu::Schedule => {
                if !self.schedule.is_empty() {
                    rows.push(PopupRow::Label(self.words.send_later.clone()));
                    map.push(MenuRow::Other);
                }
                for s in &self.schedule {
                    let mut i = Item::new(s.label.clone());
                    if let Some(d) = &s.detail {
                        i = i.detail(d.clone());
                    }
                    rows.push(i.into());
                    map.push(MenuRow::Time(s.id.clone()));
                }
                if self.send_later {
                    if !rows.is_empty() {
                        rows.push(PopupRow::Separator);
                        map.push(MenuRow::Other);
                    }
                    rows.push(Item::new(self.words.custom_time.clone()).into());
                    map.push(MenuRow::Later);
                }
            }
            MessageMenu::MoreFormatting => {
                let mut sub_at = usize::MAX;
                let (mut sub, mut sub_map) = (Vec::new(), Vec::new());
                for (k, &f) in state.hidden.iter().enumerate() {
                    if k > 0 && state.hidden[k - 1].group() != f.group() {
                        rows.push(PopupRow::Separator);
                        map.push(MenuRow::Other);
                    }
                    if f == MessageFormat::CodeBlock && !self.languages.is_empty() {
                        sub_at = rows.len();
                        lang_rows(&mut sub, &mut sub_map);
                    }
                    rows.push(
                        Item::new(self.words.formats[f.index()].clone())
                            .icon(glyphs.formats[f.index()])
                            .into(),
                    );
                    map.push(MenuRow::Format(f));
                }
                let mut menu = DropdownMenu::new(look, rows);
                if sub_at != usize::MAX {
                    menu = menu.submenu(sub_at, sub);
                }
                return Some((menu, map, sub_map, sub_at));
            }
            MessageMenu::Emoji => return None,
        }
        Some((DropdownMenu::new(look, rows), map, Vec::new(), usize::MAX))
    }

    fn opener(menu: MessageMenu) -> MessageStop {
        match menu {
            MessageMenu::MoreFormatting => MessageStop::MoreFormatting,
            MessageMenu::CodeBlock => MessageStop::Format(MessageFormat::CodeBlock),
            MessageMenu::Schedule => MessageStop::Chevron,
            MessageMenu::Emoji => MessageStop::Emoji,
        }
    }

    fn open(&self, state: &mut MessageState, menu: MessageMenu) -> MessageEvent {
        if state.open == Some(menu) {
            return self.close(state);
        }
        state.open = Some(menu);
        state.menu = MenuState::default();
        if menu == MessageMenu::Emoji {
            state.picker = PickerState::new("");
            state.picker.keyboard = state.keyboard;
        } else if let Some((m, _, _, _)) = self.open_menu(state) {
            m.handle(&mut state.menu, KeyPress::new(Key::Down));
        }
        MessageEvent::Opened(menu)
    }

    fn close(&self, state: &mut MessageState) -> MessageEvent {
        if let Some(m) = state.open.take() {
            state.focus = Self::opener(m);
        }
        state.menu = MenuState::default();
        MessageEvent::Closed
    }

    fn send(&self, state: &mut MessageState) -> MessageEvent {
        if self.disabled || self.empty(state) {
            return MessageEvent::Ignored;
        }
        state.mode = ComposerMode::Write;
        let files = if self.attach_files {
            std::mem::take(&mut state.files)
        } else {
            Vec::new()
        };
        if matches!(state.focus, MessageStop::File(_)) {
            state.focus = MessageStop::Text;
        }
        MessageEvent::Send(state.draft.value.clone(), files)
    }

    /// Let held file `i` go; focus on the next, or back on the text.
    fn remove_file(&self, state: &mut MessageState, i: usize) -> MessageEvent {
        if i >= state.files.len() {
            return MessageEvent::Ignored;
        }
        state.files.remove(i);
        state.focus = if i < state.files.len() {
            MessageStop::File(i)
        } else if i > 0 {
            MessageStop::File(i - 1)
        } else {
            MessageStop::Text
        };
        MessageEvent::Files(state.files.clone())
    }

    fn press(&self, state: &mut MessageState, s: MessageStop) -> MessageEvent {
        if self.shut(s, state) {
            return MessageEvent::Ignored;
        }
        match s {
            MessageStop::Format(MessageFormat::CodeBlock) if !self.languages.is_empty() => {
                self.open(state, MessageMenu::CodeBlock)
            }
            MessageStop::Format(f) => {
                self.apply(state, f, None);
                MessageEvent::ValueChange
            }
            MessageStop::MoreFormatting => self.open(state, MessageMenu::MoreFormatting),
            MessageStop::Write => {
                Self::set_mode(state, ComposerMode::Write);
                MessageEvent::Mode(ComposerMode::Write)
            }
            MessageStop::Preview => {
                Self::set_mode(state, ComposerMode::Preview);
                MessageEvent::Mode(ComposerMode::Preview)
            }
            MessageStop::PreviewAction => {
                let to = match state.mode {
                    ComposerMode::Write => ComposerMode::Preview,
                    ComposerMode::Preview => ComposerMode::Write,
                };
                Self::set_mode(state, to);
                MessageEvent::Mode(state.mode)
            }
            MessageStop::AlsoSend => {
                state.also_send = !state.also_send;
                MessageEvent::AlsoSend(state.also_send)
            }
            MessageStop::Add if self.attach_files => MessageEvent::PickFiles,
            MessageStop::Add => MessageEvent::Attach,
            MessageStop::File(i) => self.remove_file(state, i),
            MessageStop::TextStyle => {
                // Hiding the toolbar hides Write and Preview too: back to the text.
                if state.formatting {
                    state.mode = ComposerMode::Write;
                }
                state.formatting = !state.formatting;
                MessageEvent::Formatting(state.formatting)
            }
            MessageStop::Emoji => match self.emoji {
                EmojiSource::Picker(_) => self.open(state, MessageMenu::Emoji),
                EmojiSource::App => MessageEvent::Emoji,
                EmojiSource::None => MessageEvent::Ignored,
            },
            MessageStop::Mention => match self.mention {
                Some(true) => MessageEvent::Mention,
                Some(false) => {
                    state.mode = ComposerMode::Write;
                    match &self.mentions {
                        Some(m) => m.start(&mut state.mentions, &mut state.draft),
                        None => {
                            state.draft.insert("@");
                        }
                    }
                    state.focus = MessageStop::Text;
                    MessageEvent::ValueChange
                }
                None => MessageEvent::Ignored,
            },
            MessageStop::More => MessageEvent::More,
            MessageStop::Send => self.send(state),
            MessageStop::Chevron if self.schedule.is_empty() => {
                if self.empty(state) {
                    MessageEvent::Ignored
                } else {
                    MessageEvent::SendLater
                }
            }
            MessageStop::Chevron if !self.empty(state) => self.open(state, MessageMenu::Schedule),
            _ => MessageEvent::Ignored,
        }
    }

    fn menu_action(&self, state: &mut MessageState, ev: MenuEvent) -> MessageEvent {
        let Some((_, map, sub_map, _)) = self.open_menu(state) else {
            return MessageEvent::Ignored;
        };
        match ev {
            MenuEvent::Closed => self.close(state),
            MenuEvent::Action(row, sub) => {
                let what = match sub {
                    Some(k) => sub_map.get(k).cloned(),
                    None => map.get(row).cloned(),
                };
                let ev = match what {
                    Some(MenuRow::Format(f)) if f == MessageFormat::CodeBlock && !self.languages.is_empty() => {
                        return MessageEvent::Moved;
                    }
                    Some(MenuRow::Format(f)) => {
                        self.apply(state, f, None);
                        MessageEvent::ValueChange
                    }
                    Some(MenuRow::Fence(id)) => {
                        self.apply(state, MessageFormat::CodeBlock, Some(&id));
                        MessageEvent::ValueChange
                    }
                    Some(MenuRow::Time(id)) => MessageEvent::Schedule(id),
                    Some(MenuRow::Later) => MessageEvent::SendLater,
                    _ => return MessageEvent::Moved,
                };
                state.open = None;
                state.menu = MenuState::default();
                ev
            }
            MenuEvent::Ignored => MessageEvent::Ignored,
            _ => MessageEvent::Moved,
        }
    }

    /// Answer a key while focus is in the composer, or in its open menu or picker.
    pub fn handle(&self, state: &mut MessageState, key: KeyPress) -> MessageEvent {
        if key.alt {
            return MessageEvent::Ignored;
        }
        state.keyboard = true;
        match state.open {
            Some(MessageMenu::Emoji) => {
                let EmojiSource::Picker(p) = &self.emoji else {
                    return self.close(state);
                };
                return match p.handle(&mut state.picker, key) {
                    PickerEvent::Select { emoji, .. } => {
                        state.open = None;
                        state.draft.insert(&emoji);
                        state.focus = MessageStop::Text;
                        MessageEvent::ValueChange
                    }
                    PickerEvent::OpenChange(false) => self.close(state),
                    PickerEvent::Ignored => MessageEvent::Ignored,
                    _ => MessageEvent::Moved,
                };
            }
            Some(_) => {
                let Some((menu, _, _, _)) = self.open_menu(state) else {
                    return self.close(state);
                };
                let ev = menu.handle(&mut state.menu, key);
                return self.menu_action(state, ev);
            }
            None => {}
        }
        if self.disabled {
            return MessageEvent::Ignored;
        }
        if state.focus == MessageStop::Text
            && !self.previewing(state)
            && let Some(m) = &self.mentions
        {
            match m.key(&mut state.mentions, &mut state.draft, key) {
                Took::No => {}
                Took::Edited => return MessageEvent::ValueChange,
                _ => return MessageEvent::Moved,
            }
        }
        // The preview takes its scroll keys and steps through its own stops first.
        if state.focus == MessageStop::Text && self.previewing(state) && !state.draft.is_blank() {
            let tree = Self::preview_tree(state);
            let ev = self.preview_view(&tree, state).handle(&mut state.preview, key);
            if ev != MarkdownEvent::Ignored {
                return Self::preview_event(ev);
            }
        }
        if let Key::Tab | Key::BackTab = key.key
            && !key.ctrl
        {
            state.preview.focus = None;
            let stops: Vec<MessageStop> = state
                .stops
                .iter()
                .map(|(s, _)| *s)
                .filter(|&s| !self.shut(s, state))
                .collect();
            let at = stops.iter().position(|&s| s == state.focus);
            let to = match (at, key.key) {
                (Some(a), Key::Tab) => stops.get(a + 1),
                (Some(a), _) => a.checked_sub(1).and_then(|a| stops.get(a)),
                (None, _) => stops.iter().find(|&&s| s == MessageStop::Text),
            };
            return match to {
                Some(&s) => {
                    state.focus = s;
                    MessageEvent::Moved
                }
                None => MessageEvent::Ignored,
            };
        }
        match state.focus {
            MessageStop::Text if !self.previewing(state) => {
                let ev = self.edit(state, key);
                self.follow(state);
                ev
            }
            MessageStop::Text | MessageStop::Actions => MessageEvent::Ignored,
            MessageStop::File(i) if matches!(key.key, Key::Delete | Key::Backspace) => self.remove_file(state, i),
            s if key.is_press() => self.press(state, s),
            _ => MessageEvent::Ignored,
        }
    }

    /// The mention list follows the text and the caret.
    fn follow(&self, state: &mut MessageState) {
        if let Some(m) = &self.mentions {
            m.follow(&mut state.mentions, &state.draft);
        }
    }

    fn edit(&self, state: &mut MessageState, key: KeyPress) -> MessageEvent {
        if key.is(Key::Enter) {
            return self.send(state);
        }
        let d = &mut state.draft;
        let edited = |on: bool| {
            if on {
                MessageEvent::ValueChange
            } else {
                MessageEvent::Ignored
            }
        };
        let moved = |on: bool| if on { MessageEvent::Moved } else { MessageEvent::Ignored };
        if key.ctrl {
            return match key.key {
                Key::Char('j') | Key::Enter => edited(d.insert("\n")),
                _ => MessageEvent::Ignored,
            };
        }
        match key.key {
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
            _ => MessageEvent::Ignored,
        }
    }

    /// Text pasted at the caret, its newlines kept; with [`MessageComposer::attach_files`], a paste
    /// of nothing but paths of files held as files.
    pub fn paste(&self, state: &mut MessageState, words: &str) -> MessageEvent {
        if state.open == Some(MessageMenu::Emoji)
            && let EmojiSource::Picker(p) = &self.emoji
        {
            return match p.paste(&mut state.picker, words) {
                PickerEvent::Ignored => MessageEvent::Ignored,
                _ => MessageEvent::Moved,
            };
        }
        if self.disabled {
            return MessageEvent::Ignored;
        }
        // Files dragged onto a terminal come as their paths: held, not typed.
        if self.attach_files
            && let Some(files) = MessageFile::from_paste(words)
        {
            state.files.extend(files);
            return MessageEvent::Files(state.files.clone());
        }
        if state.focus != MessageStop::Text || self.previewing(state) {
            return MessageEvent::Ignored;
        }
        if state.draft.insert(words) {
            self.follow(state);
            MessageEvent::ValueChange
        } else {
            MessageEvent::Ignored
        }
    }

    /// Where the open picker stands: over the emoji button.
    fn picker_area(&self, window: Rect, state: &MessageState) -> Option<Rect> {
        let anchor = state.rect(MessageStop::Emoji)?;
        Some(EmojiPicker::place(window, anchor))
    }

    /// A pointer event, where the composer and its open menu were last drawn.
    pub fn pointer(&self, state: &mut MessageState, window: Rect, p: Pointer) -> MessageEvent {
        let hit = state
            .stops
            .iter()
            .rev()
            .find(|(_, r)| r.contains(p.at))
            .map(|(s, _)| *s);
        match state.open {
            Some(MessageMenu::Emoji) => {
                if let EmojiSource::Picker(picker) = &self.emoji
                    && self.picker_area(window, state).is_some_and(|r| r.contains(p.at))
                {
                    return match picker.pointer(&mut state.picker, p) {
                        PickerEvent::Select { emoji, .. } => {
                            state.open = None;
                            state.draft.insert(&emoji);
                            state.focus = MessageStop::Text;
                            MessageEvent::ValueChange
                        }
                        PickerEvent::Ignored => MessageEvent::Ignored,
                        _ => MessageEvent::Moved,
                    };
                }
                if p.kind == PointerKind::Press {
                    return self.close(state);
                }
            }
            Some(m) => {
                if let (Some((menu, _, _, _)), Some(anchor)) = (self.open_menu(state), state.rect(Self::opener(m))) {
                    let ev = menu.pointer(&mut state.menu, window, anchor, p);
                    if ev != MenuEvent::Ignored || p.kind != PointerKind::Press {
                        return self.menu_action(state, ev);
                    }
                }
            }
            None => {
                if let Some(m) = &self.mentions
                    && !self.disabled
                {
                    match m.pointer(&mut state.mentions, &mut state.draft, p) {
                        Took::No => {}
                        Took::Edited => {
                            state.focus = MessageStop::Text;
                            return MessageEvent::ValueChange;
                        }
                        Took::Moved => return MessageEvent::Moved,
                        _ => return MessageEvent::Ignored,
                    }
                }
            }
        }
        if self.disabled {
            return MessageEvent::Ignored;
        }
        if self.previewing(state)
            && !state.draft.is_blank()
            && state.preview.area.contains(p.at)
            && matches!(
                p.kind,
                PointerKind::Press | PointerKind::ScrollDown | PointerKind::ScrollUp
            )
        {
            let tree = Self::preview_tree(state);
            let ev = self.preview_view(&tree, state).pointer(&mut state.preview, p);
            if p.kind == PointerKind::Press {
                state.focus = MessageStop::Text;
                state.keyboard = false;
                if ev == MarkdownEvent::Ignored {
                    state.preview.focus = None;
                    return MessageEvent::Moved;
                }
            }
            return Self::preview_event(ev);
        }
        match p.kind {
            PointerKind::Move => {
                if state.hover == hit {
                    return MessageEvent::Ignored;
                }
                state.hover = hit;
                MessageEvent::Moved
            }
            PointerKind::Press => {
                state.keyboard = false;
                match hit {
                    Some(MessageStop::Text) | Some(MessageStop::Actions) => {
                        state.focus = hit.unwrap_or_default();
                        MessageEvent::Moved
                    }
                    Some(s) => {
                        state.focus = s;
                        self.press(state, s)
                    }
                    None => MessageEvent::Ignored,
                }
            }
            _ => MessageEvent::Ignored,
        }
    }

    /// Draw the open menu or the emoji picker over everything, last.
    pub fn render_layer(&self, window: Rect, buf: &mut Buffer, state: &mut MessageState) {
        match state.open {
            Some(MessageMenu::Emoji) => {
                if let (EmojiSource::Picker(p), Some(r)) = (&self.emoji, self.picker_area(window, state)) {
                    p.render(r, buf, &mut state.picker);
                }
            }
            Some(m) => {
                if let (Some((menu, _, _, _)), Some(anchor)) = (self.open_menu(state), state.rect(Self::opener(m))) {
                    menu.render(window, anchor, buf, &state.menu);
                }
            }
            None => {
                if let Some(m) = &self.mentions {
                    m.render(self.look, window, buf, &mut state.mentions, &state.draft);
                }
            }
        }
    }

    /// An action's face: its ink by its state, its ground under the pointer or with its menu open.
    fn action_face(&self, s: MessageStop, state: &MessageState, pressed: bool) -> Face {
        let look = self.look;
        let quiet = look.color("muted-foreground");
        if self.shut(s, state) {
            return Face {
                ground: None,
                ink: look
                    .faded("message-composer.base.disabled.action", "ink")
                    .unwrap_or(quiet),
                edge: None,
            };
        }
        let open = state.open.is_some_and(|m| Self::opener(m) == s);
        let st = if open {
            "open"
        } else if state.hover == Some(s) {
            "hover"
        } else if pressed {
            "pressed"
        } else {
            "rest"
        };
        let key = format!("message-composer.base.{st}.action");
        Face {
            ground: matches!(st, "open" | "hover")
                .then(|| look.paint(&key, "ground"))
                .flatten(),
            ink: look.paint(&key, "ink").unwrap_or(quiet),
            edge: None,
        }
    }

    fn send_face(&self, piece: &str, state: &MessageState, s: MessageStop) -> Face {
        let look = self.look;
        let empty = self.empty(state) || self.disabled;
        let st = if empty {
            "empty"
        } else if state.hover == Some(s) {
            "hover"
        } else {
            "rest"
        };
        let key = format!("message-composer.base.{st}.{piece}");
        Face {
            ground: if empty { None } else { look.paint(&key, "ground") },
            ink: look.paint(&key, "ink").unwrap_or_else(|| look.color("faint")),
            edge: (piece == "chevron" && !empty)
                .then(|| look.paint(&key, "edge"))
                .flatten(),
        }
    }
}

/// What a row of an open menu stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuRow {
    Format(MessageFormat),
    Fence(String),
    Time(String),
    Later,
    Other,
}

impl StatefulWidget for &MessageComposer<'_> {
    type State = MessageState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MessageState) {
        let area = area.intersection(buf.area);
        state.stops.clear();
        state.mentions.place(Rect::default(), Rect::default(), false);
        state.cursor_at = None;
        state.actions = None;
        if area.width < 16 || area.height < 3 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let h = self.height(area.width, state).min(area.height);
        let area = Rect::new(area.x, area.y, area.width, h);
        let key = if self.focused && !self.disabled {
            "message-composer.base.within.box"
        } else {
            "message-composer.base.rest.box"
        };
        let field = look.paint(key, "ground").unwrap_or_else(|| look.color("background"));
        let edge = if self.disabled {
            look.faded("composer.base.rest.box", "edge")
        } else {
            look.paint(key, "edge")
        }
        .unwrap_or_else(|| look.color("border-strong"));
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
        let kb = state.keyboard && self.focused && state.open.is_none();
        let ring_of = |piece: &str, inside: bool| {
            let c = look
                .ring(&format!("message-composer.base.focus.{piece}"), "ring")
                .unwrap_or_else(|| look.color("ring"));
            if inside { Ring::Inside(c) } else { Ring::Outside(c) }
        };
        let mut y = inner.y;

        // The toolbar.
        if state.formatting && y < inner.bottom() {
            let x0 = inner.x + 1;
            let room = inner.width.saturating_sub(2);
            let mode_w = self.mode_width(area.width);
            let (groups, hidden) = self.fit(room.saturating_sub(mode_w + u16::from(mode_w > 0)));
            state.hidden = hidden;
            let mut x = x0;
            let rule = look
                .paint("message-composer.base.rest.groupRule", "ground")
                .unwrap_or_else(|| look.color("border"));
            for (g, group) in groups.iter().enumerate() {
                if g > 0 {
                    buf[(x + 1, y)]
                        .set_symbol(look.box_glyphs("radius-control").down)
                        .set_style(Style::new().fg(t(rule)).bg(t(field)));
                    x += 3;
                }
                for &f in group {
                    let s = MessageStop::Format(f);
                    let face = self.action_face(s, state, false);
                    let ring = (kb && state.focus == s).then(|| ring_of("action", false));
                    chat::control(
                        look,
                        buf,
                        x,
                        y,
                        ACTION_COLS,
                        glyphs.formats[f.index()],
                        Style::new(),
                        face,
                        ring,
                    );
                    state.stops.push((s, Rect::new(x, y, ACTION_COLS, 1)));
                    x += ACTION_COLS + 1;
                }
            }
            if !state.hidden.is_empty() {
                let s = MessageStop::MoreFormatting;
                let x = if groups.is_empty() { x0 } else { x + 1 };
                let face = self.action_face(s, state, false);
                let ring = (kb && state.focus == s).then(|| ring_of("action", false));
                chat::control(look, buf, x, y, ACTION_COLS, glyphs.more, Style::new(), face, ring);
                state.stops.push((s, Rect::new(x, y, ACTION_COLS, 1)));
            }
            if self.preview {
                let end = x0 + room;
                if MessageComposer::segmented(area.width) {
                    let wb = self.mode_button(ComposerMode::Write, state);
                    let pb = self.mode_button(ComposerMode::Preview, state);
                    let px = end.saturating_sub(pb.width());
                    let wx = px.saturating_sub(1 + wb.width());
                    let wr = Rect::new(wx, y, wb.width(), 1);
                    let pr = Rect::new(px, y, pb.width(), 1);
                    (&wb).render(wr, buf);
                    (&pb).render(pr, buf);
                    state.stops.push((MessageStop::Write, wr));
                    state.stops.push((MessageStop::Preview, pr));
                } else {
                    let s = MessageStop::PreviewAction;
                    let x = end.saturating_sub(ACTION_COLS);
                    let face = self.action_face(s, state, self.previewing(state));
                    let ring = (kb && state.focus == s).then(|| ring_of("action", false));
                    chat::control(look, buf, x, y, ACTION_COLS, glyphs.eye, Style::new(), face, ring);
                    state.stops.push((s, Rect::new(x, y, ACTION_COLS, 1)));
                }
            }
            y += 1;
        }

        // The text, or the preview.
        let quiet = look.color("muted-foreground");
        let ink = look.color("foreground");
        let body = TextRole::Body.style(look);
        let text_x = inner.x + 1;
        let text_w = inner.width.saturating_sub(2);
        if self.previewing(state) {
            let rows = self.preview_rows(state, area.width);
            let r = Rect::new(text_x, y, text_w, rows.min(inner.bottom().saturating_sub(y)));
            if state.draft.is_blank() {
                let p = look
                    .paint("message-composer.base.rest.text", "placeholder")
                    .unwrap_or(quiet);
                chat::put(
                    buf,
                    r.x,
                    r.y,
                    &self.words.nothing_to_preview,
                    r.width,
                    body.patch(legible(look, Some(field), p)),
                );
            } else {
                let tree = MessageComposer::preview_tree(state);
                let view = self.preview_view(&tree, state);
                let mut preview = std::mem::take(&mut state.preview);
                if !(self.focused && state.focus == MessageStop::Text && state.open.is_none()) {
                    preview.keyboard = false;
                }
                view.render(r, buf, &mut preview);
                state.preview = preview;
            }
            state.stops.push((MessageStop::Text, r));
            y += r.height;
        } else {
            let rows = self.text_rows(state, area.width).min(inner.bottom().saturating_sub(y));
            state.text_rows = rows;
            let r = Rect::new(text_x, y, text_w, rows);
            let p = look
                .paint("message-composer.base.rest.text", "placeholder")
                .unwrap_or(quiet);
            let focus = state.focus == MessageStop::Text && self.focused && !self.disabled && state.open.is_none();
            let text_ink = if self.disabled { p } else { ink };
            state.cursor_at = state.draft.render(
                buf,
                r,
                body.patch(legible(look, Some(field), text_ink)),
                Some((&self.words.placeholder, body.patch(legible(look, Some(field), p)))),
                focus,
            );
            state.mentions.place(area, r, focus);
            state.stops.push((MessageStop::Text, r));
            y += rows;
        }

        // The files held, a row each.
        if self.attach_files {
            let x = inner.x + 1;
            let help = TextRole::Help.style(look);
            for (i, f) in state.files.iter().enumerate() {
                if y >= inner.bottom() {
                    break;
                }
                let room = inner.right().saturating_sub(x + 1);
                let detail = f.detail();
                let dw = crate::text::width(&detail) as u16;
                let name_room = room.saturating_sub(dw + 1 + 1 + ACTION_COLS + 1) as usize;
                let name = crate::text::truncate(&f.name, name_room.max(1), glyphs.ellipsis);
                let nw = chat::put(buf, x, y, &name, room, body.patch(legible(look, Some(field), ink)));
                let dx = x + nw + 1;
                let dwn = chat::put(
                    buf,
                    dx,
                    y,
                    &detail,
                    room.saturating_sub(nw + 1),
                    help.patch(legible(look, Some(field), quiet)),
                );
                let s = MessageStop::File(i);
                let rx = dx + dwn + 1;
                if rx + ACTION_COLS <= inner.right() {
                    let face = self.action_face(s, state, false);
                    let ring = (kb && state.focus == s).then(|| ring_of("action", false));
                    chat::control(look, buf, rx, y, ACTION_COLS, glyphs.close, Style::new(), face, ring);
                    state.stops.push((s, Rect::new(rx, y, ACTION_COLS, 1)));
                }
                y += 1;
            }
        }

        // Also send to.
        if let Some(channel) = &self.also_send_to
            && y < inner.bottom()
        {
            let x = inner.x + 1;
            let ink_q = look
                .paint("message-composer.base.rest.alsoSend", "ink")
                .unwrap_or(quiet);
            let help = TextRole::Help.style(look);
            let mut st = help.patch(legible(look, Some(field), ink_q));
            if kb && state.focus == MessageStop::AlsoSend && look.depth() == Depth::None {
                st = st.add_modifier(ratatui::style::Modifier::REVERSED);
            }
            let boxg = if state.also_send {
                glyphs.checkbox_on
            } else {
                glyphs.checkbox_off
            };
            let bw = chat::put(buf, x, y, boxg, 4, st);
            let words = format!(" {} ", self.words.also_send);
            let ww = chat::put(buf, x + bw, y, &words, text_w, st);
            chat::put(
                buf,
                x + bw + ww,
                y,
                channel,
                text_w.saturating_sub(bw + ww),
                help.patch(legible(look, Some(field), ink)),
            );
            if kb && state.focus == MessageStop::AlsoSend && look.depth() != Depth::None && x > inner.x {
                let ring = look.color("ring");
                buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(t(ring));
            }
            state.stops.push((MessageStop::AlsoSend, Rect::new(x, y, bw, 1)));
            y += 1;
        }

        // The row.
        if y >= inner.bottom() {
            return;
        }
        let mut x = inner.x + 1;
        let focus = state.focus;
        let mut pushed: Vec<(MessageStop, Rect)> = Vec::new();
        let mut action = |buf: &mut Buffer, x: &mut u16, s: MessageStop, glyph: &str, face: Face, piece: &str| {
            let ring = (kb && focus == s).then(|| ring_of(piece, false));
            chat::control(look, buf, *x, y, ACTION_COLS, glyph, Style::new(), face, ring);
            pushed.push((s, Rect::new(*x, y, ACTION_COLS, 1)));
            *x += ACTION_COLS + 1;
        };
        if self.attach {
            let key = if state.hover == Some(MessageStop::Add) {
                "message-composer.base.hover.add"
            } else {
                "message-composer.base.rest.add"
            };
            let face = if self.disabled {
                Face {
                    ground: look.faded(key, "ground").or_else(|| look.paint(key, "ground")),
                    ink: look
                        .faded("message-composer.base.disabled.action", "ink")
                        .unwrap_or(quiet),
                    edge: None,
                }
            } else {
                Face {
                    ground: look.paint(key, "ground"),
                    ink: look.paint(key, "ink").unwrap_or(quiet),
                    edge: None,
                }
            };
            action(buf, &mut x, MessageStop::Add, glyphs.plus, face, "add");
        }
        let face = self.action_face(MessageStop::TextStyle, state, state.formatting);
        action(buf, &mut x, MessageStop::TextStyle, glyphs.text_style, face, "action");
        if self.has_emoji() {
            let face = self.action_face(MessageStop::Emoji, state, false);
            action(buf, &mut x, MessageStop::Emoji, glyphs.react, face, "action");
        }
        if self.mention.is_some() {
            let face = self.action_face(MessageStop::Mention, state, false);
            action(buf, &mut x, MessageStop::Mention, "@", face, "action");
        }
        let send_w = ACTION_COLS + if self.has_chevron() { ACTION_COLS } else { 0 };
        let send_x = inner.right().saturating_sub(1 + send_w);
        let mut actions = None;
        if self.actions > 0 {
            let w = self.actions.min(send_x.saturating_sub(x + 1));
            actions = Some(Rect::new(x, y, w, 1));
            x += w + 1;
        }
        let more_face = self.more.then(|| self.action_face(MessageStop::More, state, false));
        let before_more = x;
        if let Some(face) = more_face {
            action(buf, &mut x, MessageStop::More, glyphs.more, face, "action");
        }
        // The app's actions stand before More in Tab's order.
        if let Some(r) = actions {
            let at = pushed
                .iter()
                .position(|(_, p)| p.x >= before_more)
                .unwrap_or(pushed.len());
            pushed.insert(at, (MessageStop::Actions, r));
            state.actions = Some(r);
        }
        state.stops.extend(pushed);
        let joined = self.has_chevron();
        let face = self.send_face("send", state, MessageStop::Send);
        let ring = (kb && state.focus == MessageStop::Send).then(|| ring_of("send", joined));
        chat::control(look, buf, send_x, y, ACTION_COLS, glyphs.send, Style::new(), face, ring);
        state
            .stops
            .push((MessageStop::Send, Rect::new(send_x, y, ACTION_COLS, 1)));
        if joined {
            let cx = send_x + ACTION_COLS;
            let face = self.send_face("chevron", state, MessageStop::Chevron);
            let ring = (kb && state.focus == MessageStop::Chevron).then(|| ring_of("chevron", true));
            let face_no_end = Face { edge: None, ..face };
            chat::control(
                look,
                buf,
                cx,
                y,
                ACTION_COLS,
                glyphs.chevron_down,
                Style::new(),
                face_no_end,
                ring,
            );
            if let (Some(e), None) = (face.edge, ring)
                && look.depth() != Depth::None
            {
                buf[(cx, y)]
                    .set_symbol(glyphs.edge_start)
                    .set_style(legible(look, face.ground, e));
            }
            state
                .stops
                .push((MessageStop::Chevron, Rect::new(cx, y, ACTION_COLS, 1)));
        }
    }
}
