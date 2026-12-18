//! CodeEditor, from sokkel-design `parts/code-editor`.
//!
//! A document in a language, colored by its tokens in the `code-*` colors, with line numbers, the
//! caret's line shaded, a selection, the bracket matching the one at the caret, undo and Tab
//! indenting. Marks wash a line or underline a range in a tone, with a dot in the lint gutter and
//! their message said in the status line while the caret is on their line ([`CodeEditor::tip`]).
//! With `search`, a find and replace bar over the text. Boxed like a field, filling a pane, or one
//! line at a control's height as a query bar.
//!
//! Drawn as the spec's `cells` note reads it (proposals c12 and c33, open questions C33). Every
//! line is a row;
//! the field variant draws the input edge at each row's ends as a text area does, the pane none,
//! the line variant is one row with no gutter. The gutter is the numbers right aligned with a
//! column each side (12 and 8 px), at least five columns (40 px), on the gutter's flat ground; the
//! caret's number in its focused ink. The lint gutter, while a mark carries a message, is two
//! columns (16 px) with the status dot in the mark's tone. The text is padded a column each side
//! and scrolls both ways to keep the caret in view; a line cut at a side shows the `ellipsis`
//! there, in `muted-foreground`, from the padding inward. A range mark is underlined in its tone; a
//! line mark washes the line. Built in: JSON, YAML, SQL and shell, colored by a small scanner
//! (strings, numbers, constants, keywords, comments, keys, punctuation, operators), markdown
//! (headings, quotes and lists, code, links, `[[links]]`, highlights, comments and tags), jq and
//! Jinja; plain text draws in the text's ink.
//!
//! The selection is its cells on the selection's flat ground, their inks kept; a selected line
//! break is the cell after its line's last character. In sixteen colors it is reverse video, and
//! plain on a line already reversed (the focused active line, a line mark). The bracket beside the
//! caret and its partner take `matchingBracket`'s focused flat ground, underlined in its flat ring,
//! while the text has focus; in sixteen colors reverse video and underlined. The find bar takes the
//! top rows inside the box, across the gutters, on `searchPanel`'s ground: the query field, next,
//! previous, match case, regexp and by word, then (editable) the replace field, replace and
//! replace all, a column apart and wrapping as the web's flex does, the close (`x`, in
//! `muted-foreground`) at the first row's end; a rule in `searchPanel`'s rule under it. Its fields
//! are drawn in `searchField`'s paints and its buttons in `searchButton`'s, `hover`'s accent under
//! the pointer. The query's `\n`, `\r`, `\t` and `\\` are the characters they name, as
//! CodeMirror's unquoted query reads them. With regexp the query is a pattern (fancy-regex's, its
//! lookarounds and backreferences included; `\d`, `\w` and `\b` in ASCII as the web's `RegExp`
//! without the `u` flag reads them), a line at a time, or across the document where it can
//! match a line break (`\s`, `\W`, `\D`, `\n`, `[^`), as CodeMirror's `RegExpCursor` reads it; its
//! replacement filling `$&` and `$1`; a pattern that does not read finds nothing (proposal c108).
//! Ctrl+D selects the word at the caret, and with a selection brings its next occurrence into
//! view, the selection kept. A match is on `searchMatch`'s
//! ground and the current one (the selection, as CodeMirror selects it) on its `selected` ground;
//! in sixteen colors and without color a match keeps the plain ground and is underlined in
//! `warning`, the current one reverse video and underlined.
//!
//! With `folding`, a fold gutter of two columns after the numbers: `chevron-down` on a line a
//! block opens on, `chevron-right` on one folded, in `foldGutter`'s ink (`foreground` under the
//! pointer); a folded row is the line to where its block opens, the `ellipsis` on
//! `foldPlaceholder`'s ground, and the line it ends on from there (proposal c89). JSON folds its
//! objects and lists, YAML by indent, markdown a heading's section. A folded block is stepped over
//! whole; the caret landing inside one opens it. In markdown with `follows`, the `[[links]]` are
//! underlined while the pointer reports Ctrl held over the editor, and Ctrl with a press follows
//! one ([`EditorEvent::Follow`]).
//!
//! The pointer ([`CodeEditor::pointer`]): a press puts the caret (Shift extends the selection, a
//! double click takes a word), a drag selects, the wheel scrolls; a press on a find bar control
//! focuses and presses it, on a fold mark folds or unfolds.
//!
//! With a `schema` (JSON or YAML), the document is checked against it as it is typed: each problem
//! is a mark with the spec's words (`CodeSchemaWords`), an error, or a warning for a deprecated
//! key; a document that is not the language is one mark where it stops being it (proposal c91).
//! Completion (`complete::draw_list`, drawn by [`CodeEditor::render_popups`]): Ctrl+Space offers
//! the schema's keys or values at the caret, and the app's `completions`; typing a word offers them
//! too, and `[[` the `links`. Up and Down choose, Enter puts one in, Escape closes; a key whose
//! object requires keys goes in with them, and Tab and Shift+Tab go through its fields. Hover: the
//! pointer resting [`HOVER_MS`] on a problem, a schema key or a word the app's `hover` knows shows a
//! tooltip once [`CodeEditor::tick`] says so; the keyboard reaches the same words in the status
//! line, for the word at the caret (proposal c90).
//!
//! Documents (proposal c96): a failed `anyOf` or `oneOf` says only the branch that fits the value
//! (its `const` properties, else the fewest issues), a `oneOf` more than one branch passes is an
//! issue of its own, and `if` picks `then` or `else`, as sokkel-ui's checker narrows ajv's. YAML is
//! read by YAML 1.2's core schema or 1.1's types (`yaml_version`), its tags read past, its `?`
//! keys and its streams read, each document of a stream checked on its own. Without a `schema`,
//! the schema a document names (a top-level `$schema`, or YAML's
//! `# yaml-language-server: $schema=` line) is asked of the app at the start and once typing in
//! its address has paused [`RESOLVE_MS`] ([`EditorEvent::Resolve`],
//! [`EditorState::resolve`]); the editor fetches nothing. A document naming the JSON Schema
//! 2020-12 dialect ([`JSON_SCHEMA_2020_12_ID`]) that the app answers none for is checked against
//! the dialect's meta-schema ([`json_schema_2020_12`], sokkel-ui's flattened copy), as the web's
//! checker carries it. [`EditorEvent::Document`] says, at the
//! start and [`READ_MS`] after an edit, that the document reads ([`CodeEditor::document`]), both
//! on the app's clock through [`CodeEditor::tick`]. A [`SharedDocument`] is one text and one
//! history several editors edit ([`EditorState::shared`]), each with its own caret.
//!
//! Reading aids (proposal c95): with `bracket_colors` each bracket that is structure (not in a
//! string or a comment) in its depth's color, `code-bracket-1` to `-3` and round again, counted
//! from the document's start; with `indent_guides` the box's down in `indentGuide`'s rule at each
//! two-column step of a line's leading spaces, over the space; with `wrap` a long line goes on in
//! the rows under it, broken after the last space that fits or else at the edge, its number on its
//! first row, the arrows, Home and End going by drawn rows. The three, folding and link following
//! are dropped past [`LARGE_DOCUMENT`]. jq and Jinja are colored as sokkel-ui's stream parsers
//! read them, their state carried from line to line. Selecting every match is left out (a
//! selection here is one range).
//!
//! The app's way in (proposal c108): [`CodeEditor::reveal`] selects a line, columns, bytes or a
//! JSON or YAML value's path and brings it to the middle of the view, the text taking the focus;
//! with `language_words` (on, as the web's `languageWords`) jq's built-in filters and keywords are
//! offered after the app's completions, at a name outside strings and comments.
//!
//! Keys: the editing keys, Enter keeping the line's indent, Tab and Shift+Tab indenting and
//! outdenting the line or the selected lines by two spaces, Ctrl+Z and Ctrl+Y undoing and redoing,
//! Ctrl+Enter running (`onRun`; Enter too in the line variant). Shift with an arrow, Home, End,
//! PageUp, PageDown or Ctrl+Home and Ctrl+End selects; Ctrl+Left and Ctrl+Right step by words;
//! Ctrl+A selects everything and Ctrl+L the caret's line, again the next (CodeMirror's own, and the
//! way to select where the terminal does not report Shift with a key); Ctrl+C, Ctrl+X and Ctrl+V
//! copy, cut and paste within the editor; typing replaces the selection. With `search`: Ctrl+F
//! opens the bar, F3 or Ctrl+G goes to the next match and Shift+F3 or Ctrl+Shift+G to the
//! previous, Enter and Shift+Enter in the query do the same, Tab and Shift+Tab go through the bar's
//! controls in their order (Tab from the close into the text, Shift+Tab from the query out of the
//! editor backward), Escape closes the bar back into the text. With `folding`: Ctrl+. folds the
//! block at the caret and Ctrl+Shift+. unfolds it, where the terminal reports them (proposal c89);
//! Ctrl+, folds every block and Ctrl+Shift+, unfolds them (proposal c95). The app's `keys`, by
//! CodeMirror's names, stand over these while the text has focus ([`EditorEvent::Bound`]).
//! Escape then Tab leaves the editor, as the
//! status line says while an editable editor has focus (`words.leave`). In the line variant Tab and
//! Shift+Tab move focus as from a field and no leave hint is said (contract 0.38.9).

mod complete;
mod fold;
mod jinja;
mod jq;
mod markdown;
mod meta;
mod read;
mod schema;
mod shared;
mod stream;

pub use complete::{Completion, CompletionKind};
pub use markdown::WikiLink;
pub use read::YamlVersion;
pub use schema::CodeSchemaWords;
pub use shared::SharedDocument;

use complete::{Offer, Tip};
pub use meta::{JSON_SCHEMA_2020_12_ID, json_schema_2020_12};
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;

use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::StatefulWidget;

/// The language a document is read and colored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Text,
    Json,
    Yaml,
    Sql,
    Shell,
    /// Notes: headings, quotes, lists, code, links and `[[links]]` to other notes.
    Markdown,
    /// jq filters: keywords, strings and their interpolation, fields, formats and built-ins.
    Jq,
    /// Jinja templates: their tags, comments and what a tag holds.
    Jinja,
}

/// How the editor stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorVariant {
    /// Boxed like an input.
    #[default]
    Field,
    /// Filling its pane edge to edge, no edge.
    Pane,
    /// One line at a control's height, as a query bar: Enter runs.
    Line,
}

/// When the caret's line is shaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveLine {
    /// While the editor has focus.
    #[default]
    On,
    Off,
    /// Even while the focus is elsewhere.
    Always,
}

/// A mark's tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkTone {
    Info,
    Warning,
    Error,
}

impl MarkTone {
    fn key(self) -> &'static str {
        match self {
            MarkTone::Info => "info",
            MarkTone::Warning => "warning",
            MarkTone::Error => "error",
        }
    }
}

/// A place to mark: a line alone is washed; a range of columns on it is underlined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The line, from 1.
    pub line: usize,
    /// Columns on the line, from 1, the end past the last: underlined.
    pub range: Option<(usize, usize)>,
    pub tone: MarkTone,
    pub message: Option<String>,
}

impl Mark {
    pub fn line(line: usize, tone: MarkTone) -> Mark {
        Mark {
            line,
            range: None,
            tone,
            message: None,
        }
    }

    pub fn range(line: usize, from: usize, to: usize, tone: MarkTone) -> Mark {
        Mark {
            range: Some((from, to)),
            ..Mark::line(line, tone)
        }
    }

    pub fn message(mut self, words: impl Into<String>) -> Mark {
        self.message = Some(words.into());
        self
    }
}

/// A place to select and bring to the middle of the view (`reveal`, [`CodeEditor::reveal`]): a
/// whole `line` (from 1), columns `from` and `to` on it (from 1, the end past the last; `to` the
/// line's end when it is left out), or without `line` bytes `from` and `to` of the document (from
/// 0). In a JSON or YAML document a `path` names a value instead, selected with its key, a list's
/// item by its index (`["steps", "2"]`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reveal {
    pub line: Option<usize>,
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub path: Option<Vec<String>>,
}

impl Reveal {
    /// A whole line, from 1.
    pub fn line(line: usize) -> Reveal {
        Reveal {
            line: Some(line),
            ..Reveal::default()
        }
    }

    /// Columns on a line, all from 1, the end past the last (a problem's line and columns).
    pub fn columns(line: usize, from: usize, to: usize) -> Reveal {
        Reveal {
            line: Some(line),
            from: Some(from),
            to: Some(to),
            path: None,
        }
    }

    /// Bytes of the document, from 0, the end past the last.
    pub fn offsets(from: usize, to: usize) -> Reveal {
        Reveal {
            from: Some(from),
            to: Some(to),
            ..Reveal::default()
        }
    }

    /// The value at a path in a JSON or YAML document, with its key.
    pub fn path<S: Into<String>>(path: impl IntoIterator<Item = S>) -> Reveal {
        Reveal {
            path: Some(path.into_iter().map(Into::into).collect()),
            ..Reveal::default()
        }
    }
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorEvent {
    /// Not the editor's: Tab after Escape, say, which leaves it.
    Ignored,
    /// The caret, the selection or the find bar moved or changed, the document did not.
    Moved,
    /// The document changed (`onValueChange`): [`EditorState::text`].
    ValueChange,
    /// Ctrl+Enter, or Enter in the line variant (`onRun`).
    Run,
    /// Escape: the next Tab leaves the editor.
    Escaped,
    /// Ctrl+C copied the selection into the editor's clipboard ([`EditorState::clipboard`]), which
    /// the app may hand on to the system's.
    Copied,
    /// A `[[link]]` pressed with Ctrl held (`onFollowLink`): [`EditorState::followed`].
    Follow,
    /// One of the app's `keys`, by its place in the list given.
    Bound(usize),
    /// The document reads, at the start and once an edit rests (`onDocument`):
    /// [`CodeEditor::document`].
    Document,
    /// The document names its schema by an address and no `schema` is given (`resolveSchema`):
    /// [`EditorState::schema_address`], answered with [`EditorState::resolve`].
    Resolve,
}

/// One of the app's key bindings, read from CodeMirror's name for it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding {
    key: Option<Key>,
    ctrl: bool,
    shift: bool,
    /// Alt or Cmd: never reported to a terminal part.
    unreachable: bool,
}

impl Binding {
    /// `Mod-s`, `Ctrl-Shift-k`, `Shift-F3`, `Mod-Enter`: modifiers then the key, as CodeMirror
    /// writes them (`Mod`, `Ctrl` or `c`, `Shift` or `s`, `Alt` or `a`, `Cmd`, `Meta` or `m`).
    fn parse(name: &str) -> Binding {
        let (mods, last) = match name.strip_suffix("--") {
            Some(head) => (head, "-"),
            None => name.rsplit_once('-').unwrap_or(("", name)),
        };
        let mut b = Binding {
            key: None,
            ctrl: false,
            shift: false,
            unreachable: false,
        };
        for m in mods.split('-').filter(|m| !m.is_empty()) {
            match m.to_ascii_lowercase().as_str() {
                "mod" | "ctrl" | "control" | "c" => b.ctrl = true,
                "shift" | "s" => b.shift = true,
                _ => b.unreachable = true,
            }
        }
        b.key = match last {
            "Enter" => Some(Key::Enter),
            "Escape" | "Esc" => Some(Key::Escape),
            "Tab" if b.shift => Some(Key::BackTab),
            "Tab" => Some(Key::Tab),
            "Backspace" => Some(Key::Backspace),
            "Delete" => Some(Key::Delete),
            "ArrowLeft" | "Left" => Some(Key::Left),
            "ArrowRight" | "Right" => Some(Key::Right),
            "ArrowUp" | "Up" => Some(Key::Up),
            "ArrowDown" | "Down" => Some(Key::Down),
            "Home" => Some(Key::Home),
            "End" => Some(Key::End),
            "PageUp" => Some(Key::PageUp),
            "PageDown" => Some(Key::PageDown),
            "Space" => Some(Key::Char(' ')),
            f if f.len() > 1 && f.starts_with('F') => f[1..].parse().ok().map(Key::F),
            c if c.chars().count() == 1 => c.chars().next().map(Key::Char),
            _ => None,
        };
        // A capital is its letter with Shift, as CodeMirror reads `Mod-S`.
        if let Some(Key::Char(c)) = b.key
            && c.is_uppercase()
        {
            b.shift = true;
        }
        b
    }

    /// Whether a press is this binding. A letter with Shift is typed in capitals, as a terminal
    /// reports Ctrl+Shift with a letter; a letter without Shift is its small one.
    fn matches(&self, key: KeyPress) -> bool {
        if self.unreachable || key.alt || key.ctrl != self.ctrl {
            return false;
        }
        match (self.key, key.key) {
            (Some(Key::Char(b)), Key::Char(c)) if b.is_alphabetic() => {
                let shifted = c.is_uppercase() || key.shift;
                c.to_lowercase().eq(b.to_lowercase()) && shifted == self.shift
            }
            (Some(Key::Char(b)), Key::Char(c)) => b == c && (!self.shift || key.shift),
            (Some(Key::BackTab), Key::BackTab) => true,
            (Some(b), k) => b == k && key.shift == self.shift,
            (None, _) => false,
        }
    }
}

/// The completion list: where the word it completes starts, the offers that match it, the
/// chosen one.
#[derive(Debug, Clone)]
struct Completing {
    from: Spot,
    /// The bytes after the caret the offer takes too (a JSON string's closing quote).
    after: usize,
    offers: Vec<Offer>,
    chosen: usize,
}

/// The app's words on a word (`hover`), a function the app keeps.
#[derive(Clone, Copy)]
struct Describe<'a>(&'a dyn Fn(&str) -> Option<String>);

impl std::fmt::Debug for Describe<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Describe")
    }
}

/// What the pointer stands over that has a hover of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hovered {
    /// A find bar button.
    Bar(FindFocus),
    /// A line's fold mark.
    Fold(usize),
}

/// A piece of a drawn row: a line and the bytes of it shown. A row is one line, or with a fold
/// the line to where the block opens, the placeholder, and the line where it ends from there on.
type Seg = (usize, usize, usize);

/// A drawn row: a row of the document as [`CodeEditor::rows`] gives it, and the cells of it
/// shown, from `from` up to `to`. Unwrapped, a row is one piece; wrapped, a long one is several,
/// the last running to its end (`usize::MAX`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    row: usize,
    from: usize,
    to: usize,
}

impl Piece {
    fn whole(row: usize) -> Piece {
        Piece {
            row,
            from: 0,
            to: usize::MAX,
        }
    }

    /// The row's last piece, which runs to its end.
    fn last(&self) -> bool {
        self.to == usize::MAX
    }
}

/// The piece a column of a row stands in: a column a wrap breaks at starts the next piece, as
/// the caret after a wrapped row's last cell stands at the next row's start.
fn piece_of(pieces: &[Piece], row: usize, col: usize) -> usize {
    let first = pieces.partition_point(|p| p.row < row);
    (first..pieces.len())
        .find(|&i| col < pieces[i].to)
        .unwrap_or(first)
        .min(pieces.len().saturating_sub(1))
}

/// A row as the last frame drew it: its pieces of lines, the first column shown, the column it
/// is cut at, and whether it is its row's first piece (where its number and fold mark stand).
#[derive(Debug, Clone, Default)]
struct DrawnRow {
    segs: Vec<Seg>,
    left: usize,
    to: usize,
    first: bool,
}

/// Where the last frame drew the editor's pieces, for the pointer.
#[derive(Debug, Clone, Default)]
struct Drawn {
    area: Rect,
    /// The text's first cell and its rows.
    text: Rect,
    /// The rows drawn, from the top.
    rows: Vec<DrawnRow>,
    /// The fold gutter's column.
    fold_x: Option<u16>,
    bar: Vec<(FindFocus, Rect)>,
}

/// A stop in the find bar, in its Tab order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindFocus {
    Query,
    Next,
    Previous,
    MatchCase,
    /// The query read as a regular expression.
    Regexp,
    ByWord,
    Replace,
    ReplaceOne,
    ReplaceAll,
    Close,
}

/// The find bar: its two fields, its two switches, whether it is open, and which stop has focus
/// (none while the focus is back in the text). Shut, it keeps its words for the next Ctrl+F.
#[derive(Debug, Clone, Default)]
struct Find {
    open: bool,
    query: String,
    query_at: usize,
    replace: String,
    replace_at: usize,
    case: bool,
    word: bool,
    regexp: bool,
    focus: Option<FindFocus>,
}

/// A place in the document: a line and a byte offset on it, both from 0.
type Spot = (usize, usize);

/// The document, the caret, the selection, the scroll, the find bar and the history: what lives
/// between frames.
#[derive(Debug, Clone)]
pub struct EditorState {
    lines: Vec<String>,
    /// The caret: a line and a byte offset on it.
    line: usize,
    col: usize,
    /// The selection's other end; the selection runs from it to the caret.
    anchor: Option<Spot>,
    top: usize,
    left: usize,
    undo: Vec<(Vec<String>, usize, usize)>,
    redo: Vec<(Vec<String>, usize, usize)>,
    pub focused: bool,
    escaped: bool,
    cursor_at: Option<Position>,
    clip: String,
    find: Option<Find>,
    /// What the last key did that the status line says once (`replaced $ matches`).
    said: Option<String>,
    /// The completion list while it is open.
    completing: Option<Completing>,
    /// A snippet's fields (a line and its bytes) and the one reached, while Tab goes through them.
    snippet: Option<(Vec<Seg>, usize)>,
    /// Where the pointer rests over the text, since when (the app's clock), and whether its
    /// tooltip shows.
    rest: Option<(Position, Option<u64>, bool)>,
    /// The schema's problems for the text they were found in, by the schema and YAML version
    /// they were found by.
    checked: RefCell<Option<Checked>>,
    /// The lines whose blocks are folded.
    folds: Vec<usize>,
    hover: Option<Hovered>,
    /// Ctrl is held over the editor, as the pointer last reported it: the links are underlined.
    held: bool,
    followed: Option<WikiLink>,
    drawn: Drawn,
    /// The wheel moved the view: the caret may stand out of it until the next key.
    scrolled: bool,
    /// A place kept in view in the caret's stead until the next key or the wheel, and whether the
    /// next frame brings it to the middle (`reveal`; Ctrl+D's next occurrence).
    show: Option<(Spot, bool)>,
    /// A press in the text is held: a drag selects.
    dragging: bool,
    /// The top row's piece shown first, when a wrapped line starts above the view.
    top_part: usize,
    /// The text's width in cells the last frame wrapped at, while it wraps.
    wrap_room: usize,
    /// The document shared with other editors, and its change this state last took.
    shared: Option<(SharedDocument, u64)>,
    /// The document's changes, counted.
    edits: u64,
    /// The document is to be read once it rests (`onDocument`).
    unread: Option<Due>,
    /// The address the document names its schema by, as read at a count of edits, and when the
    /// app is to be asked for it (`resolveSchema`).
    address: Option<String>,
    address_read: Option<u64>,
    asking: Option<Due>,
    /// The schema the app resolved for an address the document names.
    named: Option<(String, Rc<Value>)>,
}

/// The schema's problems for a text, by the schema (its address) and the YAML version.
type Checked = (String, (usize, YamlVersion), Vec<Mark>);

/// When something waits on the app's clock: at once (at the start), from the next tick, or from a
/// time the clock gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Due {
    Now,
    Unseen,
    Since(u64),
}

impl Due {
    /// Whether `wait` has passed, the clock first seen now.
    fn passed(&mut self, now: u64, wait: u64) -> bool {
        match *self {
            Due::Now => true,
            Due::Unseen => {
                *self = Due::Since(now);
                wait == 0
            }
            Due::Since(t) => now.saturating_sub(t) >= wait,
        }
    }
}

impl Default for EditorState {
    fn default() -> EditorState {
        EditorState::new("")
    }
}

impl EditorState {
    /// A document, the caret at its start.
    pub fn new(text: &str) -> EditorState {
        EditorState {
            lines: text.replace("\r\n", "\n").split('\n').map(String::from).collect(),
            line: 0,
            col: 0,
            anchor: None,
            top: 0,
            left: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            focused: false,
            escaped: false,
            cursor_at: None,
            clip: String::new(),
            find: None,
            said: None,
            completing: None,
            snippet: None,
            rest: None,
            checked: RefCell::new(None),
            folds: Vec::new(),
            hover: None,
            held: false,
            followed: None,
            drawn: Drawn::default(),
            scrolled: false,
            show: None,
            dragging: false,
            top_part: 0,
            wrap_room: 0,
            shared: None,
            edits: 0,
            unread: Some(Due::Now),
            address: None,
            address_read: None,
            asking: None,
            named: None,
        }
    }

    pub fn focused(mut self, on: bool) -> EditorState {
        self.focused = on;
        self
    }

    /// The document.
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// Replace the document without a step in the history (a new `value`). The selection goes;
    /// the find bar and the clipboard stay.
    pub fn set_text(&mut self, text: &str) {
        let caret = (self.line, self.col);
        let kept = (
            self.focused,
            std::mem::take(&mut self.clip),
            self.find.take(),
            self.shared.take(),
            self.named.take(),
        );
        *self = EditorState::new(text);
        (self.focused, self.clip, self.find, self.shared, self.named) = kept;
        self.line = caret.0.min(self.lines.len() - 1);
        self.col = Self::fit(&self.lines[self.line], caret.1);
    }

    /// An editor of a document shared with others (`doc`): the text and the history are the
    /// document's, the caret its own, opening where the last editor left it.
    pub fn shared(doc: &SharedDocument) -> EditorState {
        let d = doc.0.borrow();
        let mut state = EditorState::new("");
        state.lines = d.lines.clone();
        state.line = d.caret.0.min(state.lines.len() - 1);
        state.col = Self::fit(&state.lines[state.line], d.caret.1);
        state.shared = Some((doc.clone(), d.version));
        state
    }

    /// Take what other editors did to the shared document, and its history, before answering.
    fn join(&mut self) {
        let Some((doc, seen)) = &mut self.shared else {
            return;
        };
        let mut d = doc.0.borrow_mut();
        if d.version != *seen {
            let old = std::mem::take(&mut self.lines);
            let at = |l: usize| shared::moved(&old, &d.lines, l);
            self.line = at(self.line);
            self.anchor = self.anchor.map(|(l, c)| (at(l), c));
            self.folds = self.folds.iter().map(|&l| at(l)).collect();
            self.folds.dedup();
            self.top = at(self.top);
            self.lines = d.lines.clone();
            self.col = Self::fit(&self.lines[self.line], self.col);
            if let Some((l, c)) = self.anchor {
                self.anchor = Some((l, Self::fit(&self.lines[l], c)));
            }
            self.completing = None;
            self.snippet = None;
            *seen = d.version;
            self.edits += 1;
            self.unread = Some(Due::Unseen);
        }
        // The history is the document's: this editor's own steps (since `set_text`, say) after it.
        let mine = std::mem::take(&mut self.undo);
        self.undo = std::mem::take(&mut d.undo);
        self.undo.extend(mine);
        let mine = std::mem::take(&mut self.redo);
        self.redo = std::mem::take(&mut d.redo);
        self.redo.extend(mine);
    }

    /// Count an edit, for the document to be read again once it rests.
    fn changed(&mut self, event: EditorEvent) {
        if event == EditorEvent::ValueChange {
            self.edits += 1;
            self.unread = Some(Due::Unseen);
        }
    }

    /// The address the document names its schema by (`$schema`, or a YAML
    /// `# yaml-language-server: $schema=` line), as the last tick read it; the app resolves it
    /// when [`EditorEvent::Resolve`] asks.
    pub fn schema_address(&self) -> Option<&str> {
        self.address.as_deref()
    }

    /// The schema the app found for an address the document names (`resolveSchema`), checked
    /// against and completed from while the document names it and no `schema` is given; `None`
    /// where there is none. The 2020-12 dialect's address with no answer is checked against its
    /// meta-schema ([`json_schema_2020_12`]).
    pub fn resolve(&mut self, address: &str, schema: Option<Value>) {
        self.named = schema.map(|s| (address.to_string(), Rc::new(s)));
    }

    /// Hand the shared document what this editor did, its history and where its caret is.
    fn leave(&mut self) {
        let Some((doc, seen)) = &mut self.shared else {
            return;
        };
        let mut d = doc.0.borrow_mut();
        if d.lines != self.lines {
            d.lines = self.lines.clone();
            d.version += 1;
            *seen = d.version;
        }
        d.undo = std::mem::take(&mut self.undo);
        d.redo = std::mem::take(&mut self.redo);
        d.caret = (self.line, self.col);
    }

    /// The caret: its line and its column, both from 1.
    pub fn caret(&self) -> (usize, usize) {
        (self.line + 1, text::width(&self.lines[self.line][..self.col]) + 1)
    }

    /// Put the caret on a line and a column, both from 1. The selection goes.
    pub fn set_caret(&mut self, line: usize, col: usize) {
        self.anchor = None;
        (self.line, self.col) = self.spot(line, col);
    }

    /// The selection, from its start to its end, each a line and a column from 1 (the end past
    /// the last character); `None` while nothing is selected.
    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let (a, b) = self.span()?;
        let at = |(l, c): Spot| (l + 1, text::width(&self.lines[l][..c]) + 1);
        Some((at(a), at(b)))
    }

    /// Select from one place to another, each a line and a column from 1; the caret at `to`.
    pub fn select(&mut self, from: (usize, usize), to: (usize, usize)) {
        self.anchor = Some(self.spot(from.0, from.1));
        (self.line, self.col) = self.spot(to.0, to.1);
    }

    /// The selected text, if any.
    pub fn selected(&self) -> Option<String> {
        let (a, b) = self.span()?;
        Some(self.between(a, b))
    }

    /// What Ctrl+C or Ctrl+X last put in the editor's clipboard, which Ctrl+V puts in.
    pub fn clipboard(&self) -> &str {
        &self.clip
    }

    /// Fill the editor's clipboard (from the system's, say), for Ctrl+V.
    pub fn set_clipboard(&mut self, text: &str) {
        self.clip = text.to_string();
    }

    /// Open the find bar with a query, its field focused (`defaultSearch`).
    pub fn open_find(&mut self, query: &str) {
        let f = self.find.get_or_insert_with(Find::default);
        f.query = query.to_string();
        f.query_at = f.query.len();
        f.open = true;
        f.focus = Some(FindFocus::Query);
    }

    /// Whether the find bar is open.
    pub fn find_open(&self) -> bool {
        self.find.as_ref().is_some_and(|f| f.open)
    }

    /// Shut the find bar, keeping its words.
    fn shut_find(&mut self) {
        if let Some(f) = self.find.as_mut() {
            f.open = false;
            f.focus = None;
        }
    }

    /// The find bar's stop with focus; `None` while the bar is shut or the text has focus.
    pub fn find_focus(&self) -> Option<FindFocus> {
        self.find.as_ref().filter(|f| f.open)?.focus
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
    }

    /// A place as a byte of the document.
    fn offset(&self, at: Spot) -> usize {
        self.lines[..at.0].iter().map(|l| l.len() + 1).sum::<usize>() + at.1
    }

    /// A byte of the document as a place.
    fn spot_of(&self, mut at: usize) -> Spot {
        for (l, line) in self.lines.iter().enumerate() {
            if at <= line.len() {
                return (l, Self::fit(line, at));
            }
            at -= line.len() + 1;
        }
        let l = self.lines.len() - 1;
        (l, self.lines[l].len())
    }

    /// A mark over the document's bytes `a..b`, cut at the first line's end.
    fn mark_bytes(&self, a: usize, b: usize, tone: MarkTone, words: String) -> Mark {
        let (l, x) = self.spot_of(a);
        let (l2, y) = self.spot_of(b.max(a));
        let line = &self.lines[l];
        let y = if l2 == l { y } else { line.len() };
        let from = text::width(&line[..x]) + 1;
        let to = (text::width(&line[..y]) + 1).max(from + 1);
        Mark::range(l + 1, from, to, tone).message(words)
    }

    /// Whether the completion list is open.
    pub fn completing(&self) -> bool {
        self.completing.is_some()
    }

    /// The offers the completion list shows, best first, and the chosen one's place.
    pub fn offered(&self) -> (Vec<String>, usize) {
        self.completing.as_ref().map_or((Vec::new(), 0), |c| {
            (c.offers.iter().map(|o| o.label.clone()).collect(), c.chosen)
        })
    }

    /// The `[[link]]` the last [`EditorEvent::Follow`] followed.
    pub fn followed(&self) -> Option<&WikiLink> {
        self.followed.as_ref()
    }

    /// The lines whose blocks are folded, each from 1.
    pub fn folded(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.folds.iter().map(|l| l + 1).collect();
        out.sort_unstable();
        out
    }

    fn spot(&self, line: usize, col: usize) -> Spot {
        let l = line.saturating_sub(1).min(self.lines.len() - 1);
        (l, Self::to_col(&self.lines[l], col.saturating_sub(1)))
    }

    /// A byte offset on a line, put back on a character's boundary and the line.
    fn fit(line: &str, mut col: usize) -> usize {
        col = col.min(line.len());
        while !line.is_char_boundary(col) {
            col -= 1;
        }
        col
    }

    fn to_col(line: &str, cols: usize) -> usize {
        let mut used = 0;
        for (i, c) in line.char_indices() {
            if used >= cols {
                return i;
            }
            used += text::char_width(c);
        }
        line.len()
    }

    /// The selection in document order, while it holds anything.
    fn span(&self) -> Option<(Spot, Spot)> {
        let a = self.anchor?;
        let b = (self.line, self.col);
        match a.cmp(&b) {
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Less => Some((a, b)),
            std::cmp::Ordering::Greater => Some((b, a)),
        }
    }

    fn between(&self, a: Spot, b: Spot) -> String {
        if a.0 == b.0 {
            return self.lines[a.0][a.1..b.1].to_string();
        }
        let mut out = self.lines[a.0][a.1..].to_string();
        for l in &self.lines[a.0 + 1..b.0] {
            out.push('\n');
            out.push_str(l);
        }
        out.push('\n');
        out.push_str(&self.lines[b.0][..b.1]);
        out
    }

    /// Take the selection out of the document, the caret where it started.
    fn cut_out(&mut self) -> bool {
        let Some((a, b)) = self.span() else {
            self.anchor = None;
            return false;
        };
        let tail = self.lines[b.0][b.1..].to_string();
        self.lines.drain(a.0 + 1..=b.0);
        self.lines[a.0].truncate(a.1);
        self.lines[a.0].push_str(&tail);
        (self.line, self.col) = a;
        self.anchor = None;
        true
    }

    /// Text put in at the caret, lines and all, the caret after it.
    fn put(&mut self, text: &str) {
        let rest = self.lines[self.line].split_off(self.col);
        let mut parts = text.split('\n');
        let l = self.line;
        self.lines[l].push_str(parts.next().unwrap_or(""));
        self.col = self.lines[l].len();
        for p in parts {
            self.line += 1;
            self.lines.insert(self.line, p.to_string());
            self.col = p.len();
        }
        let l = self.line;
        self.lines[l].push_str(&rest);
    }

    fn keep(&mut self) {
        self.undo.push((self.lines.clone(), self.line, self.col));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Past a megabyte (`LARGE_DOCUMENT`, 1,000,000 characters): folding, bracket colors, indent
    /// guides and link following are dropped.
    fn large(&self) -> bool {
        let bytes: usize = self.lines.iter().map(|l| l.len() + 1).sum::<usize>() - 1;
        bytes > LARGE_DOCUMENT && self.lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() - 1 > LARGE_DOCUMENT
    }

    fn here(&self) -> &str {
        &self.lines[self.line]
    }

    fn prev(&self) -> usize {
        self.here()[..self.col].char_indices().last().map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        self.here()[self.col..]
            .chars()
            .next()
            .map_or(self.col, |c| self.col + c.len_utf8())
    }

    fn vertical(&mut self, to: usize) {
        let cols = text::width(&self.here()[..self.col]);
        self.line = to.min(self.lines.len() - 1);
        self.col = Self::to_col(&self.lines[self.line].clone(), cols);
    }

    /// A word step, as CodeMirror's group moves: over the spaces, then over one group (a word's
    /// letters, or a run of other characters).
    fn word_step(&mut self, forward: bool) {
        let kind = |c: char| {
            if c.is_whitespace() {
                0
            } else if is_word(c) {
                1
            } else {
                2
            }
        };
        if forward {
            if self.col == self.here().len() {
                if self.line + 1 < self.lines.len() {
                    self.line += 1;
                    self.col = 0;
                }
                return;
            }
            let rest: Vec<(usize, char)> = self.here()[self.col..].char_indices().collect();
            let mut i = 0;
            while i < rest.len() && kind(rest[i].1) == 0 {
                i += 1;
            }
            let k = rest.get(i).map(|c| kind(c.1));
            while i < rest.len() && Some(kind(rest[i].1)) == k {
                i += 1;
            }
            self.col += rest.get(i).map_or(self.here().len() - self.col, |c| c.0);
        } else {
            if self.col == 0 {
                if self.line > 0 {
                    self.line -= 1;
                    self.col = self.here().len();
                }
                return;
            }
            let before: Vec<(usize, char)> = self.here()[..self.col].char_indices().collect();
            let mut i = before.len();
            while i > 0 && kind(before[i - 1].1) == 0 {
                i -= 1;
            }
            let k = (i > 0).then(|| kind(before[i - 1].1));
            while i > 0 && Some(kind(before[i - 1].1)) == k {
                i -= 1;
            }
            self.col = before.get(i).map_or(0, |c| c.0);
        }
    }

    /// The lines a Tab or Shift+Tab works on: the caret's, or each the selection touches (a
    /// selection ending at a line's start leaves that line out).
    fn indent_lines(&self) -> std::ops::RangeInclusive<usize> {
        match self.span() {
            Some((a, b)) if b.0 > a.0 && b.1 == 0 => a.0..=b.0 - 1,
            Some((a, b)) => a.0..=b.0,
            None => self.line..=self.line,
        }
    }

    /// The find bar's query as it searches, while it has one that reads.
    fn query(&self) -> Option<Query> {
        let f = self.find.as_ref().filter(|f| !f.query.is_empty())?;
        if !f.regexp {
            return Some(Query::Words(unquote(&f.query)));
        }
        let re = fancy_regex::RegexBuilder::new(&ascii_classes(&f.query))
            .case_insensitive(!f.case)
            .multi_line(true)
            .backtrack_limit(BACKTRACK_LIMIT)
            .build()
            .ok()?;
        Some(Query::Pattern(re, across(&f.query)))
    }

    /// Where each line starts, as a byte of the document.
    fn starts(&self) -> Vec<usize> {
        let mut at = 0;
        self.lines
            .iter()
            .map(|l| {
                let s = at;
                at += l.len() + 1;
                s
            })
            .collect()
    }

    /// Every match of the find bar's query, in document order, each where it starts and ends.
    /// A query on one line is looked for a line at a time; words with a line break in them, and a
    /// pattern that can match one, across the whole document (CodeMirror's
    /// `MultilineRegExpCursor`).
    fn matches(&self) -> Vec<(Spot, Spot)> {
        let Some(query) = self.query() else {
            return Vec::new();
        };
        let f = self.find.as_ref().expect("a query is the find bar's");
        let whole = match &query {
            Query::Words(q) => q.contains('\n'),
            Query::Pattern(_, across) => *across,
        };
        let find = |hay: &str| match &query {
            Query::Words(q) => find_in(hay, q, f.case, f.word),
            Query::Pattern(re, _) => find_pattern(hay, re, f.word),
        };
        let mut out = Vec::new();
        if whole {
            let starts = self.starts();
            let at = |b: usize| {
                let l = starts.partition_point(|&s| s <= b) - 1;
                (l, b - starts[l])
            };
            for (a, b) in find(&self.text()).into_iter().take(MATCH_LIMIT) {
                out.push((at(a), at(b)));
            }
            return out;
        }
        for (l, line) in self.lines.iter().enumerate() {
            for (a, b) in find(line) {
                out.push(((l, a), (l, b)));
                if out.len() >= MATCH_LIMIT {
                    return out;
                }
            }
        }
        out
    }

    /// What a match from `a` to `b` is replaced with: the replace field's words (`\n`, `\r`,
    /// `\t` and `\\` read as the query's are), and with regexp its `$&` and `$1` filled from the
    /// match.
    fn replacement(&self, a: Spot, b: Spot) -> String {
        let Some(f) = self.find.as_ref() else {
            return String::new();
        };
        let with = unquote(&f.replace);
        let Some(Query::Pattern(re, across)) = self.query() else {
            return with;
        };
        let (hay, from, to) = if across {
            (self.text(), self.offset(a), self.offset(b))
        } else {
            (self.lines[a.0].clone(), a.1, b.1)
        };
        match re.captures_from_pos(hay.as_str(), from) {
            Ok(Some(c)) if c.get(0).is_some_and(|m| m.start() == from && m.end() == to) => expand(&with, &c),
            _ => with,
        }
    }

    /// Ctrl+D, as CodeMirror's `selectNextOccurrence` starts: with nothing selected, select the
    /// word at the caret; with a selection, its next occurrence after it (round the document's
    /// end, a whole word where the selection is one) would be a second range, which an editor
    /// holding one range drops, so the selection stays and only that occurrence is brought into
    /// view (proposal c95).
    fn next_occurrence(&mut self) -> EditorEvent {
        let Some((a, b)) = self.span() else {
            let line = &self.lines[self.line];
            let start = line[..self.col]
                .char_indices()
                .rev()
                .take_while(|c| is_word(c.1))
                .last()
                .map_or(self.col, |c| c.0);
            let end = self.col
                + line[self.col..]
                    .chars()
                    .take_while(|c| is_word(*c))
                    .map(char::len_utf8)
                    .sum::<usize>();
            if start == end {
                return EditorEvent::Ignored;
            }
            self.anchor = Some((self.line, start));
            self.col = end;
            return EditorEvent::Moved;
        };
        let text = self.text();
        let (from, to) = (self.offset(a), self.offset(b));
        let sought = &text[from..to];
        let word = |x: usize, y: usize| {
            text[..x].chars().next_back().is_none_or(|c| !is_word(c))
                && text[y..].chars().next().is_none_or(|c| !is_word(c))
                && text[x..y].chars().next().is_some_and(is_word)
                && text[x..y].chars().all(is_word)
        };
        let whole = word(from, to);
        let fits = |x: usize| !whole || word(x, x + sought.len());
        let after = text[to..].match_indices(sought).map(|(i, _)| to + i).find(|&x| fits(x));
        let hit = after.or_else(|| {
            text[..EditorState::fit(&text, from.saturating_sub(1))]
                .match_indices(sought)
                .map(|(i, _)| i)
                .find(|&x| x != from && fits(x))
        });
        let Some(x) = hit else {
            return EditorEvent::Ignored;
        };
        self.show = Some((self.spot_of(x + sought.len()), false));
        EditorEvent::Moved
    }

    /// Select the next match after the selection (or the caret), or the previous before it,
    /// round the document's end. False where nothing matches.
    fn find_step(&mut self, forward: bool) -> bool {
        let all = self.matches();
        let (from, to) = self.span().unwrap_or(((self.line, self.col), (self.line, self.col)));
        let hit = if forward {
            all.iter().find(|m| m.0 >= to && m.1 != to).or_else(|| all.first())
        } else {
            all.iter()
                .rev()
                .find(|m| m.1 <= from && m.0 != from)
                .or_else(|| all.last())
        };
        let Some(&(a, b)) = hit else { return false };
        self.anchor = Some(a);
        (self.line, self.col) = b;
        true
    }
}

/// The find bar's query as it searches: words, or a pattern and whether it can match a line
/// break.
enum Query {
    Words(String),
    Pattern(fancy_regex::Regex, bool),
}

/// The most matches the find bar marks and steps through.
const MATCH_LIMIT: usize = 10_000;

/// How far a pattern with a lookaround or a backreference may go back before it is given up
/// (fancy-regex's backtracking; a pattern without them runs in time linear in the text).
const BACKTRACK_LIMIT: usize = 1_000_000;

/// A query's or a replacement's `\n`, `\r`, `\t` and `\\` as the characters they name, as
/// CodeMirror's `SearchQuery` reads them where the search is not literal.
fn unquote(text: &str) -> String {
    let mut out = String::new();
    let mut cs = text.chars().peekable();
    while let Some(c) = cs.next() {
        if c == '\\' {
            let named = match cs.peek() {
                Some('n') => Some('\n'),
                Some('r') => Some('\r'),
                Some('t') => Some('\t'),
                Some('\\') => Some('\\'),
                _ => None,
            };
            if let Some(n) = named {
                cs.next();
                out.push(n);
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// The word characters of a pattern on the web: CodeMirror's search builds a JavaScript `RegExp`
/// without the `u` flag, where `\d`, `\w` and `\b` know ASCII only.
const ASCII_WORD: &str = "0-9A-Za-z_";

/// A pattern with `\d`, `\w`, `\b` and their opposites read as the web's search reads them, in
/// ASCII (fancy-regex has no `(?-u)`): `\d` is `[0-9]`, `\w` `[0-9A-Za-z_]` (without the case
/// folding that adds the Kelvin sign and the long s), and `\b` a lookaround on either side. In a
/// class `\d` and `\w` are their ranges and `\D` and `\W` a nested class. Any other escape is
/// kept as written.
fn ascii_classes(pattern: &str) -> String {
    let boundary = format!("(?-i:(?<![{ASCII_WORD}])(?=[{ASCII_WORD}])|(?<=[{ASCII_WORD}])(?![{ASCII_WORD}]))");
    let not_boundary = format!("(?-i:(?<![{ASCII_WORD}])(?![{ASCII_WORD}])|(?<=[{ASCII_WORD}])(?=[{ASCII_WORD}]))");
    let mut out = String::with_capacity(pattern.len());
    let mut cs = pattern.chars().peekable();
    // How deep in classes the pattern stands, as fancy-regex nests them.
    let mut depth = 0usize;
    while let Some(c) = cs.next() {
        match c {
            '\\' => {
                let Some(n) = cs.next() else {
                    out.push(c);
                    break;
                };
                match (n, depth > 0) {
                    ('d', false) => out.push_str("[0-9]"),
                    ('D', _) => out.push_str("[^0-9]"),
                    ('w', false) => out.push_str(&format!("(?-i:[{ASCII_WORD}])")),
                    ('W', false) => out.push_str(&format!("(?-i:[^{ASCII_WORD}])")),
                    ('W', true) => out.push_str(&format!("[^{ASCII_WORD}]")),
                    ('d', true) => out.push_str("0-9"),
                    ('w', true) => out.push_str(ASCII_WORD),
                    ('b', false) => out.push_str(&boundary),
                    ('B', false) => out.push_str(&not_boundary),
                    _ => {
                        out.push(c);
                        out.push(n);
                    }
                }
            }
            '[' => {
                depth += 1;
                out.push(c);
                if cs.peek() == Some(&'^') {
                    out.push('^');
                    cs.next();
                }
                // A `]` straight after the opening is a letter of the class.
                if cs.peek() == Some(&']') {
                    out.push(']');
                    cs.next();
                }
            }
            ']' if depth > 0 => {
                depth -= 1;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Whether a pattern can match a line break, as CodeMirror tells it (`\s`, `\W`, `\D`, `\n`,
/// `\r`, a line break, or `[^`): such a pattern is matched across the document, any other a line
/// at a time.
fn across(pattern: &str) -> bool {
    let b = pattern.as_bytes();
    b.windows(2)
        .any(|w| w[0] == b'\\' && b"sWDnr".contains(&w[1]) || w == b"[^")
        || pattern.contains(['\n', '\r'])
}

/// A letter of a word, as CodeMirror's word characters and the hover's word are.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a match from byte `a` to `b` of `hay` stands as a whole word, as CodeMirror's word test
/// reads it: at each end a word stops or starts, so a match beginning or ending in a space needs
/// no space beside it.
fn whole_word(hay: &str, a: usize, b: usize) -> bool {
    let before = |at: usize| hay[..at].chars().next_back().is_some_and(is_word);
    let after = |at: usize| hay[at..].chars().next().is_some_and(is_word);
    (!before(a) || !after(a)) && (!after(b) || !before(b))
}

/// Where a query is found in a text: byte ranges, without overlaps. Without `case` letters match
/// either case; with `word` a match stands as a whole word.
fn find_in(hay: &str, query: &str, case: bool, word: bool) -> Vec<(usize, usize)> {
    let q: Vec<char> = query.chars().collect();
    let cs: Vec<(usize, char)> = hay.char_indices().collect();
    let same = |a: char, b: char| a == b || (!case && a.to_lowercase().eq(b.to_lowercase()));
    let mut out = Vec::new();
    let mut i = 0;
    while i + q.len() <= cs.len() && !q.is_empty() {
        if (0..q.len()).all(|k| same(cs[i + k].1, q[k])) {
            let end = cs.get(i + q.len()).map_or(hay.len(), |c| c.0);
            if !word || whole_word(hay, cs[i].0, end) {
                out.push((cs[i].0, end));
                i += q.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Where a regular expression matches in a text: byte ranges, empty matches left out, as
/// CodeMirror's `RegExpQuery` leaves them; with `word` a match stands as a whole word. A pattern
/// given up (too much backtracking) finds nothing more.
fn find_pattern(hay: &str, re: &fancy_regex::Regex, word: bool) -> Vec<(usize, usize)> {
    re.find_iter(hay)
        .map_while(Result::ok)
        .filter(|m| m.start() < m.end() && (!word || whole_word(hay, m.start(), m.end())))
        .map(|m| (m.start(), m.end()))
        .collect()
}

/// A replacement as CodeMirror's `RegExpQuery` writes it: `$&` the match, `$1` and on its groups
/// (the longest run of digits that names one), `$$` a dollar sign.
fn expand(with: &str, caps: &fancy_regex::Captures<str>) -> String {
    let mut out = String::new();
    let mut cs = with.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match cs.peek() {
            Some('$') => {
                cs.next();
                out.push('$');
            }
            Some('&') => {
                cs.next();
                out.push_str(caps.get(0).map_or("", |m| m.as_str()));
            }
            Some(d) if d.is_ascii_digit() => {
                let mut n = String::new();
                while let Some(&d) = cs.peek()
                    && d.is_ascii_digit()
                {
                    n.push(d);
                    cs.next();
                }
                // The longest run of the digits that names a group, the rest kept as written; none,
                // and the dollar and its digits are kept.
                match (1..=n.len()).rev().find_map(|k| {
                    let i: usize = n[..k].parse().ok()?;
                    (i > 0 && i < caps.len()).then_some((i, k))
                }) {
                    Some((i, k)) => {
                        out.push_str(caps.get(i).map_or("", |m| m.as_str()));
                        out.push_str(&n[k..]);
                    }
                    None => {
                        out.push('$');
                        out.push_str(&n);
                    }
                }
            }
            _ => out.push('$'),
        }
    }
    out
}

/// The scanner's token kinds, each a `syntax-*` paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Plain,
    Keyword,
    Operator,
    Punctuation,
    String,
    Number,
    Constant,
    Comment,
    Property,
    Heading,
    Link,
    /// A note's `#tag`.
    Tag,
    /// A `==highlight==`.
    Inserted,
    /// A backslash and the character it keeps plain.
    Escape,
    /// A function's name where it is called (jq's built-ins).
    Function,
    /// A template's tag (Jinja's `{{`, `{%` and their closes).
    Element,
    /// What the language cannot read.
    Invalid,
}

impl Token {
    fn piece(self) -> Option<&'static str> {
        Some(match self {
            Token::Plain => return None,
            Token::Keyword => "syntax-keyword",
            Token::Operator => "syntax-operator",
            Token::Punctuation => "syntax-punctuation",
            Token::String => "syntax-string",
            Token::Number => "syntax-number",
            Token::Constant => "syntax-constant",
            Token::Comment => "syntax-comment",
            Token::Property => "syntax-property",
            Token::Heading => "syntax-heading",
            Token::Link => "syntax-link",
            Token::Tag => "syntax-attribute",
            Token::Inserted => "syntax-inserted",
            Token::Escape => "syntax-regexp",
            Token::Function => "syntax-function",
            Token::Element => "syntax-tag",
            Token::Invalid => "syntax-invalid",
        })
    }
}

const SQL_KEYWORDS: &[&str] = &[
    "select", "from", "where", "and", "or", "not", "insert", "into", "values", "update", "set", "delete", "join",
    "left", "right", "inner", "outer", "on", "group", "by", "order", "having", "limit", "as", "create", "table",
    "drop", "alter", "with", "union", "distinct", "case", "when", "then", "else", "end", "in", "is", "like", "asc",
    "desc",
];

const SHELL_KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until", "case", "esac", "function",
    "return", "export", "local",
];

/// One line split into tokens: each a byte range and its kind.
fn scan(lang: Language, line: &str) -> Vec<(usize, usize, Token)> {
    let mut out = Vec::new();
    if lang == Language::Text {
        out.push((0, line.len(), Token::Plain));
        return out;
    }
    match lang {
        Language::Markdown => return markdown::scan(line),
        Language::Jq => return jq::scan(line, &mut jq::Jq::default()),
        Language::Jinja => return jinja::scan(line, &mut jinja::Jinja::default()),
        _ => {}
    }
    let b = line.as_bytes();
    let mut i = 0;
    let comment_at = |i: usize| match lang {
        Language::Yaml | Language::Shell => b[i] == b'#' && (i == 0 || b[i - 1].is_ascii_whitespace()),
        Language::Sql => line[i..].starts_with("--"),
        _ => false,
    };
    // A YAML key: the word before the first `: ` or a line-ending `:`, after the indent and a dash.
    let yaml_key = if lang == Language::Yaml {
        let start = line.len() - line.trim_start_matches([' ', '-']).len();
        line[start..]
            .find(':')
            .filter(|&k| line[start + k + 1..].is_empty() || line[start + k + 1..].starts_with(' '))
            .map(|k| (start, start + k))
    } else {
        None
    };
    while i < b.len() {
        let c = b[i];
        if let Some((ks, ke)) = yaml_key
            && i == ks
            && ke > ks
        {
            out.push((ks, ke, Token::Property));
            i = ke;
            continue;
        }
        if comment_at(i) {
            out.push((i, b.len(), Token::Comment));
            break;
        }
        if c == b'"' || c == b'\'' {
            let mut j = i + 1;
            while j < b.len() && b[j] != c {
                if b[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(b.len());
            // A JSON string before a colon is a key.
            let rest = line[end..].trim_start();
            let kind = if lang == Language::Json && rest.starts_with(':') {
                Token::Property
            } else {
                Token::String
            };
            out.push((i, end, kind));
            i = end;
            continue;
        }
        if c.is_ascii_digit() || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit) && lang != Language::Shell)
        {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b'_') {
                j += 1;
            }
            out.push((i, j, Token::Number));
            i = j;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' || c == b'$' {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'-' && lang != Language::Sql)
            {
                j += 1;
            }
            let word = &line[i..j];
            let lower = word.to_lowercase();
            let kind = match lower.as_str() {
                "true" | "false" | "null" | "yes" | "no" | "~" => Token::Constant,
                w if lang == Language::Sql && SQL_KEYWORDS.contains(&w) => Token::Keyword,
                w if lang == Language::Shell && SHELL_KEYWORDS.contains(&w) => Token::Keyword,
                _ if lang == Language::Shell && word.starts_with('$') => Token::Constant,
                _ => Token::Plain,
            };
            out.push((i, j, kind));
            i = j;
            continue;
        }
        if c.is_ascii() && !c.is_ascii_whitespace() {
            let kind = if b"{}[](),:;".contains(&c) {
                Token::Punctuation
            } else {
                Token::Operator
            };
            out.push((i, i + 1, kind));
            i += 1;
            continue;
        }
        // Whitespace and wider characters, as they are.
        let w = line[i..].chars().next().map_or(1, char::len_utf8);
        out.push((i, i + w, Token::Plain));
        i += w;
    }
    out
}

/// The brackets on a line that the language reads as brackets (not inside a string or a
/// comment): each a byte offset and the bracket.
fn brackets(lang: Language, line: &str) -> Vec<(usize, u8)> {
    let b = line.as_bytes();
    match lang {
        Language::Text | Language::Markdown => b
            .iter()
            .enumerate()
            .filter(|(_, c)| b"()[]{}".contains(c))
            .map(|(i, c)| (i, *c))
            .collect(),
        Language::Jq | Language::Jinja => brackets_in(line, &scan(lang, line)),
        _ => scan(lang, line)
            .into_iter()
            .filter(|&(a, e, k)| k == Token::Punctuation && e == a + 1 && b"()[]{}".contains(&b[a]))
            .map(|(a, _, _)| (a, b[a]))
            .collect(),
    }
}

/// The brackets in a line's tokens: every bracket outside a string, an escape and a comment, as
/// CodeMirror's bracket colors leave out a bracket inside text (a JSON key's counts, as the web's
/// does).
fn brackets_in(line: &str, tokens: &[(usize, usize, Token)]) -> Vec<(usize, u8)> {
    let b = line.as_bytes();
    tokens
        .iter()
        .filter(|t| !matches!(t.2, Token::String | Token::Comment | Token::Escape))
        .flat_map(|&(a, e, _)| (a..e).filter(|&i| b"()[]{}".contains(&b[i])).map(|i| (i, b[i])))
        .collect()
}

/// The document's lines split into tokens, a language that keeps its state from line to line
/// (jq's strings, Jinja's tags and comments, markdown's fences) carrying it on, as far as line
/// `to`.
fn lex(lang: Language, lines: &[String], to: usize) -> Vec<Vec<(usize, usize, Token)>> {
    let lines = &lines[..(to + 1).min(lines.len())];
    match lang {
        Language::Jq => {
            let mut st = jq::Jq::default();
            lines.iter().map(|l| jq::scan(l, &mut st)).collect()
        }
        Language::Jinja => {
            let mut st = jinja::Jinja::default();
            lines.iter().map(|l| jinja::scan(l, &mut st)).collect()
        }
        Language::Markdown => markdown::fenced(lines)
            .into_iter()
            .zip(lines)
            .map(|(f, l)| {
                if f {
                    vec![(0, l.len(), Token::String)]
                } else {
                    scan(lang, l)
                }
            })
            .collect(),
        _ => lines.iter().map(|l| scan(lang, l)).collect(),
    }
}

/// The characters past which folding, bracket colors, indent guides and link following are
/// dropped (`LARGE_DOCUMENT`).
pub const LARGE_DOCUMENT: usize = 1_000_000;

/// The indent step an indent guide marks, in columns (CodeMirror's `indentUnit`, two spaces).
const INDENT_UNIT: usize = 2;

/// How many depths the bracket colors go through before they start again (`BRACKET_DEPTHS`).
const BRACKET_DEPTHS: usize = 3;

/// How long the pointer rests on a word before its tooltip shows, in ms (`hoverTime`).
pub const HOVER_MS: u64 = 300;

/// How long the document rests after an edit before it is read for the app (`onDocument`), in
/// milliseconds.
pub const READ_MS: u64 = 300;

/// How long typing in the address a document names its schema by pauses before the app is asked
/// for it (`resolveSchema`), in milliseconds.
pub const RESOLVE_MS: u64 = 500;

/// How far a bracket's partner is looked for, in characters (CodeMirror's `maxScanDistance`).
const BRACKET_REACH: usize = 10_000;

/// The editor's own words (`CODE_EDITOR_WORDS`, and the find bar's, which the web takes from
/// CodeMirror's `phrases`), with their English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeEditorWords {
    /// How to leave an editor whose Tab indents (`codeEditor.leave`).
    pub leave: String,
    /// The query field's placeholder (`Find`).
    pub find: String,
    /// The replace field's placeholder (`Replace`).
    pub replace: String,
    pub next: String,
    pub previous: String,
    pub match_case: String,
    pub regexp: String,
    pub by_word: String,
    /// The button that replaces the current match (`replace`).
    pub replace_one: String,
    pub replace_all: String,
    /// The bar's close, said in the status line as its glyph has no words.
    pub close: String,
    /// What replace all did, `$` the count (`replaced $ matches`).
    pub replaced: String,
}

impl Default for CodeEditorWords {
    fn default() -> CodeEditorWords {
        CodeEditorWords {
            leave: "Tab indents. Press Escape, then Tab, to move on.".into(),
            find: "Find".into(),
            replace: "Replace".into(),
            next: "next".into(),
            previous: "previous".into(),
            match_case: "match case".into(),
            regexp: "regexp".into(),
            by_word: "by word".into(),
            replace_one: "replace".into(),
            replace_all: "replace all".into(),
            close: "close".into(),
            replaced: "replaced $ matches".into(),
        }
    }
}

/// The find bar's query and replace fields: 20 columns of text inside the edges and padding,
/// down to a third of the bar (at least 12) where it is narrow.
const FIND_FIELD: u16 = 24;

/// A code editor. Build it each frame; draw it with its [`EditorState`], which holds the document.
#[derive(Debug, Clone)]
pub struct CodeEditor<'a> {
    look: &'a Look,
    language: Language,
    variant: EditorVariant,
    read_only: bool,
    line_numbers: bool,
    active_line: ActiveLine,
    marks: Vec<Mark>,
    invalid: bool,
    placeholder: Option<String>,
    runs: bool,
    search: bool,
    folding: bool,
    follows: bool,
    schema: Option<&'a Value>,
    schema_words: CodeSchemaWords,
    completions: Vec<Completion>,
    language_words: bool,
    links: Vec<Completion>,
    describe: Option<Describe<'a>>,
    words: CodeEditorWords,
    bracket_colors: bool,
    indent_guides: bool,
    wrap: bool,
    keys: Vec<Binding>,
    yaml_version: YamlVersion,
}

impl<'a> CodeEditor<'a> {
    pub fn new(look: &'a Look) -> CodeEditor<'a> {
        CodeEditor {
            look,
            language: Language::Text,
            variant: EditorVariant::Field,
            read_only: false,
            line_numbers: true,
            active_line: ActiveLine::On,
            marks: Vec::new(),
            invalid: false,
            placeholder: None,
            runs: false,
            search: false,
            folding: false,
            follows: false,
            schema: None,
            schema_words: CodeSchemaWords::default(),
            completions: Vec::new(),
            language_words: true,
            links: Vec::new(),
            describe: None,
            words: CodeEditorWords::default(),
            bracket_colors: false,
            indent_guides: false,
            wrap: false,
            keys: Vec::new(),
            yaml_version: YamlVersion::V1_2,
        }
    }

    pub fn language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }

    pub fn variant(mut self, variant: EditorVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Not editable, still focusable.
    pub fn read_only(mut self, on: bool) -> Self {
        self.read_only = on;
        self
    }

    /// The line numbers' gutter (on by default; never in the line variant).
    pub fn line_numbers(mut self, on: bool) -> Self {
        self.line_numbers = on;
        self
    }

    pub fn active_line(mut self, active: ActiveLine) -> Self {
        self.active_line = active;
        self
    }

    pub fn marks(mut self, marks: impl IntoIterator<Item = Mark>) -> Self {
        self.marks = marks.into_iter().collect();
        self
    }

    /// The critical edge outside a pane.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// The app runs the document (`onRun`): Ctrl+Enter, and Enter in the line variant.
    pub fn runs(mut self, on: bool) -> Self {
        self.runs = on;
        self
    }

    /// The find and replace bar, opened with Ctrl+F (`search`; never in the line variant).
    pub fn search(mut self, on: bool) -> Self {
        self.search = on;
        self
    }

    /// A fold gutter and the fold keys, for the languages that know their blocks (`folding`).
    pub fn folding(mut self, on: bool) -> Self {
        self.folding = on;
        self
    }

    /// The YAML version a YAML document's plain values are read by, for the schema check, its
    /// hover and completion and the document handed out (`yamlVersion`, 1.2 by default).
    pub fn yaml_version(mut self, version: YamlVersion) -> Self {
        self.yaml_version = version;
        self
    }

    /// Brackets colored by their depth (`bracketColors`), in `code-bracket-1` to `-3` and round
    /// again. Off past a megabyte.
    pub fn bracket_colors(mut self, on: bool) -> Self {
        self.bracket_colors = on;
        self
    }

    /// A rule at each indent step of a line's leading spaces (`indentGuides`). Off past a
    /// megabyte.
    pub fn indent_guides(mut self, on: bool) -> Self {
        self.indent_guides = on;
        self
    }

    /// Long lines folded at the text's edge onto the rows under them (`wrap`), where they would
    /// scroll sideways.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// More bindings by CodeMirror's key names (`keys`: `Mod-s`, `Ctrl-Shift-k`, `F5`,
    /// `Mod-Enter`), standing over the editor's own while the text has focus. A press of one is
    /// [`EditorEvent::Bound`] with its place in this list; the app reads the document from the
    /// state. Mod is Ctrl; a name with Alt or Cmd never reaches a terminal part and is never
    /// matched (principle 17).
    pub fn keys<S: AsRef<str>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.keys = names.into_iter().map(|n| Binding::parse(n.as_ref())).collect();
        self
    }

    /// In markdown, a `[[link]]` pressed with Ctrl held is followed (`onFollowLink`): the press is
    /// [`EditorEvent::Follow`] and the link [`EditorState::followed`].
    pub fn follows(mut self, on: bool) -> Self {
        self.follows = on;
        self
    }

    /// A JSON Schema a JSON or YAML document is checked against as it is typed, and completed
    /// from (`schema`): its problems are marks with their words, its keys and values offered.
    pub fn schema(mut self, schema: &'a Value) -> Self {
        self.schema = Some(schema);
        self
    }

    /// The words the schema check says (`CodeSchemaWords`).
    pub fn schema_words(mut self, words: CodeSchemaWords) -> Self {
        self.schema_words = words;
        self
    }

    /// Words offered while typing, beside the schema's (`completions`); an app's word replaces
    /// the schema's of the same label.
    pub fn completions(mut self, words: impl IntoIterator<Item = Completion>) -> Self {
        self.completions = words.into_iter().collect();
        self
    }

    /// Whether the language's own words are offered beside the completions (`languageWords`, on
    /// by default): jq's built-in filters and keywords, at a name outside strings and comments,
    /// after the app's words and without those of a label the app gives.
    pub fn language_words(mut self, on: bool) -> Self {
        self.language_words = on;
        self
    }

    /// The names a `[[link]]` completes from as it is typed (`links`).
    pub fn links(mut self, names: impl IntoIterator<Item = Completion>) -> Self {
        self.links = names.into_iter().collect();
        self
    }

    /// What a word is (`hover`): shown in a tooltip once the pointer rests on it, and said in the
    /// status line while the caret stands in it.
    pub fn hover(mut self, describe: &'a dyn Fn(&str) -> Option<String>) -> Self {
        self.describe = Some(Describe(describe));
        self
    }

    pub fn words(mut self, words: CodeEditorWords) -> Self {
        self.words = words;
        self
    }

    fn searches(&self) -> bool {
        self.search && self.variant != EditorVariant::Line
    }

    /// What the status line says: what the last key did once (`replaced $ matches`); the find
    /// bar's close by its name while it has focus; the messages of the marks on the caret's line;
    /// else, while the text is editable and its Tab indents, how to leave it (`words.leave`, which
    /// sokkel-ui reads to a screen reader on the editable text).
    pub fn tip(&self, state: &EditorState) -> Option<String> {
        if let Some(said) = &state.said {
            return Some(said.clone());
        }
        if self.searches() && state.find_focus().is_some() {
            return (state.find_focus() == Some(FindFocus::Close)).then(|| self.words.close.clone());
        }
        if let Some(c) = &state.completing
            && let Some(o) = c.offers.get(c.chosen)
        {
            return o.docs.clone().or_else(|| o.detail.clone());
        }
        let line = state.line + 1;
        let marks = self.all_marks(state);
        let said: Vec<&str> = marks
            .iter()
            .filter(|m| m.line == line)
            .filter_map(|m| m.message.as_deref())
            .collect();
        if !said.is_empty() {
            return Some(said.join(" "));
        }
        if let Some(Tip::Hover(detail, words)) = self.tip_at(state, (state.line, state.col), true) {
            return Some(match detail {
                Some(d) if !words.is_empty() => format!("{d}: {words}"),
                Some(d) => d,
                None => words,
            });
        }
        (!self.read_only && self.variant != EditorVariant::Line).then(|| self.words.leave.clone())
    }

    fn gutter_width(&self, state: &EditorState) -> u16 {
        if !self.line_numbers || self.variant == EditorVariant::Line {
            return 0;
        }
        let digits = state.lines.len().to_string().len() as u16;
        (digits + 2).max(crate::cells::cols(40.0))
    }

    fn folds(&self, state: &EditorState) -> bool {
        self.folding && self.variant != EditorVariant::Line && !state.large()
    }

    fn fold_width(&self, state: &EditorState) -> u16 {
        if self.folds(state) { crate::cells::cols(16.0) } else { 0 }
    }

    /// The block line `l` folds, while it is folded.
    fn folded_block(&self, state: &EditorState, l: usize) -> Option<fold::Block> {
        if !state.folds.contains(&l) {
            return None;
        }
        fold::block(self.language, &state.lines, l)
    }

    /// The document as drawn: a row a line, a folded block's lines joined into the row it opens
    /// on, the hidden lines left out.
    fn rows(&self, state: &EditorState) -> Vec<Vec<Seg>> {
        let mut out = Vec::new();
        let mut l = 0;
        while l < state.lines.len() {
            let mut segs = Vec::new();
            let (mut line, mut from) = (l, 0);
            loop {
                match self.folded_block(state, line).filter(|b| b.from >= from) {
                    Some(b) => {
                        segs.push((line, from, b.from));
                        (line, from) = b.to;
                    }
                    None => {
                        segs.push((line, from, state.lines[line].len()));
                        break;
                    }
                }
            }
            out.push(segs);
            l = line + 1;
        }
        out
    }

    /// The rows as drawn: each row whole, or with `wrap` cut into pieces as wide as the text, a
    /// break after the last space that fits (CSS's `break-spaces`, as CodeMirror's `lineWrapping`
    /// reads), else at the edge; a placeholder is never cut.
    fn pieces(&self, state: &EditorState, rows: &[Vec<Seg>]) -> Vec<Piece> {
        let room = state.wrap_room;
        if !self.wraps() || room == 0 {
            return (0..rows.len()).map(Piece::whole).collect();
        }
        let ph = self.placeholder_width();
        let mut out = Vec::new();
        for (r, segs) in rows.iter().enumerate() {
            let (mut start, mut col, mut brk) = (0usize, 0usize, None);
            let units = segs.iter().enumerate().flat_map(|(i, &(l, a, b))| {
                let chars = state.lines[l][a..b].chars().map(|c| (text::char_width(c), c == ' '));
                chars.chain((i + 1 < segs.len()).then_some((ph, false)))
            });
            for (w, space) in units {
                if col + w > start + room && col > start {
                    let at = brk.filter(|&b| b > start).unwrap_or(col);
                    out.push(Piece {
                        row: r,
                        from: start,
                        to: at,
                    });
                    (start, brk) = (at, None);
                }
                col += w;
                if space {
                    brk = Some(col);
                }
            }
            out.push(Piece {
                row: r,
                from: start,
                to: usize::MAX,
            });
        }
        out
    }

    fn wraps(&self) -> bool {
        self.wrap && self.variant != EditorVariant::Line
    }

    /// The column a press at column `col` of a drawn piece stands for: within a wrapped piece, at
    /// most its last cell, so the caret stays on the row pressed.
    fn within(piece_to: usize, col: usize) -> usize {
        if piece_to == usize::MAX {
            col
        } else {
            col.min(piece_to.saturating_sub(1))
        }
    }

    /// The placeholder's width in cells.
    fn placeholder_width(&self) -> usize {
        text::width(self.look.glyphs().ellipsis)
    }

    /// The row a place stands on and its column there, in cells.
    fn row_of(&self, state: &EditorState, rows: &[Vec<Seg>], at: Spot) -> (usize, usize) {
        let ph = self.placeholder_width();
        for (r, segs) in rows.iter().enumerate() {
            let mut col = 0;
            for (i, &(l, a, b)) in segs.iter().enumerate() {
                if l == at.0 && a <= at.1 && at.1 <= b {
                    return (r, col + text::width(&state.lines[l][a..at.1]));
                }
                col += text::width(&state.lines[l][a..b]);
                if i + 1 < segs.len() {
                    col += ph;
                }
            }
        }
        (
            rows.iter()
                .position(|s| s[0].0 >= at.0)
                .unwrap_or(rows.len().saturating_sub(1)),
            0,
        )
    }

    /// The place a column of a row stands for: in a placeholder, where its block opens.
    fn spot_in(&self, state: &EditorState, segs: &[Seg], col: usize) -> Spot {
        let ph = self.placeholder_width();
        let mut at = 0;
        for (i, &(l, a, b)) in segs.iter().enumerate() {
            let piece = &state.lines[l][a..b];
            let w = text::width(piece);
            if col < at + w {
                return (l, a + EditorState::to_col(piece, col - at));
            }
            at += w;
            if i + 1 < segs.len() {
                if col < at + ph {
                    return (l, b);
                }
                at += ph;
            }
        }
        let &(l, _, b) = segs.last().unwrap_or(&(0, 0, 0));
        (l, b)
    }

    /// Up and Down by drawn rows, past folded blocks and through a wrapped line's rows.
    fn vertical_rows(&self, state: &mut EditorState, by: isize) {
        let rows = self.rows(state);
        let pieces = self.pieces(state, &rows);
        let (r, col) = self.row_of(state, &rows, (state.line, state.col));
        let i = piece_of(&pieces, r, col);
        let to = pieces[(i as isize + by).clamp(0, pieces.len() as isize - 1) as usize];
        let want = Self::within(to.to, col - pieces[i].from + to.from);
        (state.line, state.col) = self.spot_in(state, &rows[to.row], want);
    }

    /// Open the folds that hide the caret, and forget those whose block is gone.
    fn unfold_caret(&self, state: &mut EditorState) {
        let caret = (state.line, state.col);
        let (lang, lines) = (self.language, &state.lines);
        state.folds.retain(|&l| {
            l < lines.len() && fold::block(lang, lines, l).is_some_and(|b| !(caret > (l, b.from) && caret < b.to))
        });
    }

    /// Fold the block that opens on the caret's row (Ctrl+.).
    fn fold_here(&self, state: &mut EditorState) -> EditorEvent {
        let rows = self.rows(state);
        let (r, _) = self.row_of(state, &rows, (state.line, state.col));
        let Some(l) = rows[r]
            .iter()
            .map(|s| s.0)
            .find(|&l| !state.folds.contains(&l) && fold::block(self.language, &state.lines, l).is_some())
        else {
            return EditorEvent::Ignored;
        };
        state.folds.push(l);
        let caret = (state.line, state.col);
        if let Some(b) = fold::block(self.language, &state.lines, l)
            && caret > (l, b.from)
            && caret <= b.to
        {
            (state.line, state.col) = (l, b.from);
            state.anchor = None;
        }
        EditorEvent::Moved
    }

    /// Fold every block (CodeMirror's `foldAll`): from the document's start, each line's block
    /// that is not inside one folded already.
    pub fn fold_all(&self, state: &mut EditorState) -> EditorEvent {
        if !self.folds(state) {
            return EditorEvent::Ignored;
        }
        let before = state.folds.clone();
        let mut l = 0;
        while l < state.lines.len() {
            match fold::block(self.language, &state.lines, l) {
                Some(b) => {
                    if !state.folds.contains(&l) {
                        state.folds.push(l);
                    }
                    l = b.to.0 + 1;
                }
                None => l += 1,
            }
        }
        // The caret inside a block folded now stands where the block opens.
        let caret = (state.line, state.col);
        for &l in &state.folds {
            if let Some(b) = fold::block(self.language, &state.lines, l)
                && caret > (l, b.from)
                && caret <= b.to
            {
                (state.line, state.col, state.anchor) = (l, b.from, None);
                break;
            }
        }
        if state.folds == before {
            EditorEvent::Ignored
        } else {
            EditorEvent::Moved
        }
    }

    /// Unfold every block (CodeMirror's `unfoldAll`).
    pub fn unfold_all(&self, state: &mut EditorState) -> EditorEvent {
        if state.folds.is_empty() {
            return EditorEvent::Ignored;
        }
        state.folds.clear();
        EditorEvent::Moved
    }

    /// Unfold the blocks folded on the caret's row (Ctrl+Shift+.).
    fn unfold_here(&self, state: &mut EditorState) -> EditorEvent {
        let rows = self.rows(state);
        let (r, _) = self.row_of(state, &rows, (state.line, state.col));
        let lines: Vec<usize> = rows[r].iter().map(|s| s.0).collect();
        let before = state.folds.len();
        state.folds.retain(|l| !lines.contains(l));
        if state.folds.len() == before {
            EditorEvent::Ignored
        } else {
            EditorEvent::Moved
        }
    }

    /// Whether the document is JSON (else YAML), where it is one of them.
    fn data_json(&self) -> Option<bool> {
        match self.language {
            Language::Json => Some(true),
            Language::Yaml => Some(false),
            _ => None,
        }
    }

    /// The schema the document is checked against: the one given, else the one the app resolved
    /// for the address the document names, else, where that address is the 2020-12 dialect's,
    /// its meta-schema ([`json_schema_2020_12`]), as the web's checker carries it.
    fn schema_of<'s>(&'s self, state: &'s EditorState) -> Option<&'s Value> {
        self.data_json()?;
        self.schema.or_else(|| {
            let address = state.address.as_deref()?;
            match &state.named {
                Some((named, schema)) if named == address => Some(&**schema),
                _ => meta::names_2020_12(address).then(json_schema_2020_12),
            }
        })
    }

    /// The language the schema reads, while a schema is given for JSON or YAML.
    fn schema_json(&self, state: &EditorState) -> Option<bool> {
        self.schema_of(state)?;
        self.data_json()
    }

    /// The document read, where a schema reads it.
    fn read_doc(&self, state: &EditorState) -> Option<Result<read::Read, read::Broken>> {
        let json = self.schema_json(state)?;
        let text = state.text();
        Some(if json {
            read::json(&text)
        } else {
            read::yaml(&text, self.yaml_version)
        })
    }

    /// What the schema finds in the document, as marks with their words (`onProblems`): a
    /// syntax error where the text stops being the language, else each issue where it sits. A
    /// deprecated key is a warning, the rest errors.
    pub fn problems(&self, state: &EditorState) -> Vec<Mark> {
        let (Some(json), Some(schema)) = (self.schema_json(state), self.schema_of(state)) else {
            return Vec::new();
        };
        let text = state.text();
        let by = (std::ptr::from_ref(schema) as usize, self.yaml_version);
        if let Some((seen, seen_by, marks)) = state.checked.borrow().as_ref()
            && *seen == text
            && *seen_by == by
        {
            return marks.clone();
        }
        let mut out = Vec::new();
        if !text.trim().is_empty() {
            let read = if json {
                read::json(&text)
            } else {
                read::yaml(&text, self.yaml_version)
            };
            match read {
                Err((a, b)) => {
                    let language = if json { "JSON" } else { "YAML" };
                    let words = self.schema_words.syntax.replace("{language}", language);
                    out.push(state.mark_bytes(a, b, MarkTone::Error, words));
                }
                Ok(read) => {
                    // Each document of a stream is checked on its own.
                    let found = read
                        .each()
                        .into_iter()
                        .flat_map(|(value, spans)| schema::check(schema, value).into_iter().map(move |f| (f, spans)));
                    for (found, spans) in found {
                        let (a, b) = schema::place(&found, spans, &text);
                        let tone = if found.critical {
                            MarkTone::Error
                        } else {
                            MarkTone::Warning
                        };
                        out.push(state.mark_bytes(a, b, tone, self.schema_words.say(&found)));
                    }
                }
            }
        }
        *state.checked.borrow_mut() = Some((text, by, out.clone()));
        out
    }

    /// The app's marks and the schema's problems.
    fn all_marks(&self, state: &EditorState) -> Vec<Mark> {
        let mut out = self.marks.clone();
        out.extend(self.problems(state));
        out
    }

    /// The offers at the caret, and where the word they complete starts: a `[[link]]`'s names,
    /// else the schema's keys or values and the app's words. `explicit` is Ctrl+Space, which offers
    /// where no word is typed yet.
    fn offers_here(&self, state: &EditorState, explicit: bool) -> Option<(Spot, usize, Vec<Offer>)> {
        let line = state.here();
        let before = &line[..state.col];
        if !self.links.is_empty()
            && let Some(open) = before.rfind("[[")
            && !before[open + 2..].contains(['[', ']'])
        {
            let closed = line[state.col..].starts_with("]]");
            let offers = self
                .links
                .iter()
                .map(|c| {
                    let mut o = Offer::from(c);
                    if !closed {
                        o.insert.push_str("]]");
                    }
                    o
                })
                .collect();
            return Some(((state.line, open + 2), 0, offers));
        }
        let mut found: Option<(Spot, usize, Vec<Offer>)> = None;
        if let (Some(json), Some(schema)) = (self.schema_json(state), self.schema_of(state)) {
            let text = state.text();
            let pos = state.offset((state.line, state.col));
            let slot = if json {
                schema::json_slot(&text, pos).map(|mut s| {
                    s.from = state.spot_of(s.from).1;
                    s
                })
            } else {
                Some(schema::yaml_slot(&state.lines, state.line, state.col))
            };
            if let Some(slot) = slot
                && !(slot.from == state.col && !explicit && !(json && slot.quoted))
            {
                let column = text::width(&line[..slot.from]);
                let indent = line.len() - line.trim_start().len();
                let present = if !slot.at_key {
                    Vec::new()
                } else if json {
                    schema::json_keys(&text, pos)
                } else {
                    schema::yaml_keys(&state.lines, state.line, column)
                };
                let doc = if json {
                    read::json(&text)
                } else {
                    read::yaml(&text, self.yaml_version)
                }
                .ok();
                let offers = schema::options(
                    schema,
                    json,
                    &slot,
                    &present,
                    column,
                    indent,
                    doc.as_ref().map(|d| &d.value),
                    &self.schema_words,
                );
                if !offers.is_empty() {
                    // Inside a JSON string an offer takes the whole string, its quotes included.
                    let (from, after) = if slot.quoted {
                        (slot.from - 1, usize::from(line[state.col..].starts_with('"')))
                    } else {
                        (slot.from, 0)
                    };
                    found = Some(((state.line, from), after, offers));
                }
            }
        }
        if !self.completions.is_empty() {
            let word: usize = before
                .chars()
                .rev()
                .take_while(|c| is_word(*c))
                .map(char::len_utf8)
                .sum();
            let mut from = state.col - word;
            if before[..from].ends_with(['$', '@']) {
                from -= 1;
            }
            let after_dot = before[..from].ends_with('.');
            if from < state.col || explicit || after_dot {
                let mine: Vec<Offer> = self.completions.iter().map(Offer::from).collect();
                match &mut found {
                    Some((at, _, offers)) if at.1 == from => {
                        offers.retain(|o| !mine.iter().any(|m| m.label == o.label));
                        offers.extend(mine);
                    }
                    Some(_) => {}
                    None => found = Some(((state.line, from), 0, mine)),
                }
            }
        }
        // The language's own words after the app's, where they complete the same word.
        if let Some(from) = self.language_word_start(state, explicit) {
            let theirs = jq::words().iter().map(Offer::from).collect::<Vec<_>>();
            match &mut found {
                Some((at, _, offers)) if at.1 == from => {
                    let taken: Vec<String> = offers.iter().map(|o| o.label.clone()).collect();
                    offers.extend(theirs.into_iter().filter(|o| !taken.contains(&o.label)));
                }
                Some(_) => {}
                None => found = Some(((state.line, from), 0, theirs)),
            }
        }
        found
    }

    /// Where the word the language's own words complete starts, where they are offered: jq's, with
    /// `language_words` on.
    fn language_word_start(&self, state: &EditorState, explicit: bool) -> Option<usize> {
        if self.language != Language::Jq || !self.language_words {
            return None;
        }
        let lexed = lex(self.language, &state.lines, state.line);
        let tokens = lexed.get(state.line).map_or(&[][..], Vec::as_slice);
        jq::word_start(state.here(), state.col, tokens, explicit)
    }

    /// Open the list at the caret, or close it where nothing is offered.
    fn complete(&self, state: &mut EditorState, explicit: bool) -> bool {
        if self.read_only
            || self.variant == EditorVariant::Line
                && self.completions.is_empty()
                && !(self.language == Language::Jq && self.language_words)
        {
            state.completing = None;
            return false;
        }
        let Some((from, after, all)) = self.offers_here(state, explicit) else {
            state.completing = None;
            return false;
        };
        let typed = state.here()[from.1..state.col].trim_start_matches('"').to_string();
        let offers = complete::filter(&all, &typed);
        if offers.is_empty() {
            state.completing = None;
            return false;
        }
        state.completing = Some(Completing {
            from,
            after,
            offers,
            chosen: 0,
        });
        true
    }

    /// Put the chosen offer in for the word it completes, its selection or its first snippet
    /// field selected.
    fn accept(&self, state: &mut EditorState) -> EditorEvent {
        let Some(c) = state.completing.take() else {
            return EditorEvent::Ignored;
        };
        let Some(o) = c.offers.get(c.chosen).cloned() else {
            return EditorEvent::Ignored;
        };
        state.keep();
        let end = (state.col + c.after).min(state.here().len());
        state.anchor = Some(c.from);
        (state.line, state.col) = (state.line, end);
        state.cut_out();
        let start = state.offset((state.line, state.col));
        state.put(&o.insert);
        let at = |state: &EditorState, i: usize| state.spot_of(start + i);
        if let Some(&(a, b)) = o.fields.first() {
            let fields: Vec<Seg> = o
                .fields
                .iter()
                .map(|&(a, b)| {
                    let s = at(state, a);
                    (s.0, s.1, at(state, b).1)
                })
                .collect();
            state.anchor = Some(at(state, a));
            (state.line, state.col) = at(state, b);
            state.snippet = Some((fields, 0));
        } else if let Some((a, b)) = o.select {
            state.anchor = Some(at(state, a));
            (state.line, state.col) = at(state, b);
        }
        EditorEvent::ValueChange
    }

    /// A key while the completion list is open, or a snippet's fields are reached by Tab;
    /// `None` where the key is the editor's own.
    fn list_key(&self, state: &mut EditorState, key: KeyPress) -> Option<EditorEvent> {
        if let Some(c) = state.completing.as_mut()
            && !key.ctrl
        {
            let n = c.offers.len();
            match key.key {
                Key::Down => c.chosen = (c.chosen + 1) % n,
                Key::Up => c.chosen = (c.chosen + n - 1) % n,
                Key::PageDown => c.chosen = (c.chosen + complete::LIST_ROWS).min(n - 1),
                Key::PageUp => c.chosen = c.chosen.saturating_sub(complete::LIST_ROWS),
                Key::Enter => return Some(self.accept(state)),
                Key::Escape => state.completing = None,
                _ => return None,
            }
            return Some(EditorEvent::Moved);
        }
        let (fields, at) = state.snippet.clone()?;
        match key.key {
            Key::Tab | Key::BackTab if !key.ctrl => {
                let to = if key.key == Key::Tab {
                    at + 1
                } else {
                    at.checked_sub(1)?
                };
                match fields.get(to) {
                    Some(&(l, a, b)) => {
                        state.anchor = Some((l, a));
                        (state.line, state.col) = (l, b);
                        state.snippet = Some((fields, to));
                    }
                    None => {
                        state.snippet = None;
                        state.anchor = None;
                    }
                }
                Some(EditorEvent::Moved)
            }
            Key::Escape => {
                state.snippet = None;
                None
            }
            _ => None,
        }
    }

    /// What a tooltip at a place would say: the problem there, the schema's words on the key
    /// there, or the app's words on the word there. `caret` leaves problems to the status line's
    /// marks.
    fn tip_at(&self, state: &EditorState, at: Spot, caret: bool) -> Option<Tip> {
        let line = &state.lines[at.0];
        let col = text::width(&line[..at.1]) + 1;
        if !caret
            && let Some(m) = self
                .all_marks(state)
                .into_iter()
                .filter(|m| m.line == at.0 + 1 && m.message.is_some())
                .find(|m| m.range.is_none_or(|(a, b)| col >= a && col < b.max(a + 1)))
        {
            return Some(Tip::Problem(m.tone, m.message.unwrap_or_default()));
        }
        if let Some(schema) = self.schema_of(state)
            && let Some(Ok(read)) = self.read_doc(state)
            && let Some((_, kind, words)) = schema::hover(schema, &read, state.offset(at))
        {
            return Some(Tip::Hover(Some(kind), words.unwrap_or_default()));
        }
        let describe = self.describe?;
        let start: usize = line[..at.1]
            .char_indices()
            .rev()
            .take_while(|c| is_word(c.1) || c.1 == '$' || c.1 == '@')
            .last()
            .map_or(at.1, |c| c.0);
        let end = at.1
            + line[at.1..]
                .chars()
                .take_while(|c| is_word(*c))
                .map(char::len_utf8)
                .sum::<usize>();
        if start == end {
            return None;
        }
        (describe.0)(&line[start..end]).map(|w| Tip::Hover(None, w))
    }

    /// The document read into a value (`onDocument`), where it is JSON or YAML and reads: the
    /// value and, for a YAML stream of more than one document, every document.
    pub fn document(&self, state: &EditorState) -> Option<(Value, Option<Vec<Value>>)> {
        let json = self.data_json()?;
        let text = state.text();
        let read = if json {
            read::json(&text)
        } else {
            read::yaml(&text, self.yaml_version)
        }
        .ok()?;
        let all = read.documents.map(|d| d.into_iter().map(|(v, _)| v).collect());
        Some((read.value, all))
    }

    /// The app's clock (`now_ms`, rising). [`EditorEvent::Resolve`] asks for the schema the
    /// document names, at the start and once typing in its address has paused 500 ms;
    /// [`EditorEvent::Document`] says the document reads, once at the start and 300 ms after the
    /// last edit; once the pointer has rested 300 ms on the text its tooltip shows
    /// ([`CodeEditor::render_popups`]), Moved. One a tick, in that order.
    pub fn tick(&self, state: &mut EditorState, now_ms: u64) -> EditorEvent {
        state.join();
        if let Some(json) = self.data_json()
            && self.schema.is_none()
        {
            if state.address_read != Some(state.edits) {
                let first = state.address_read.is_none();
                state.address_read = Some(state.edits);
                let address = schema::named(&state.text(), json);
                if first || address != state.address {
                    state.asking = address.is_some().then_some(if first { Due::Now } else { Due::Unseen });
                    state.address = address;
                }
            }
            // Every clock sees this tick, the one answered or not.
            if let Some(due) = state.unread.as_mut() {
                due.passed(now_ms, READ_MS);
            }
            if let Some((_, since, _)) = state.rest.as_mut() {
                since.get_or_insert(now_ms);
            }
            if let Some(due) = state.asking.as_mut()
                && due.passed(now_ms, RESOLVE_MS)
            {
                state.asking = None;
                return EditorEvent::Resolve;
            }
        }
        if let Some((_, since, _)) = state.rest.as_mut() {
            since.get_or_insert(now_ms);
        }
        if let Some(due) = state.unread.as_mut()
            && due.passed(now_ms, READ_MS)
        {
            state.unread = None;
            if self.document(state).is_some() {
                return EditorEvent::Document;
            }
        }
        let Some((at, since, shown)) = state.rest.as_mut() else {
            return EditorEvent::Ignored;
        };
        let since = *since.get_or_insert(now_ms);
        if !*shown && now_ms.saturating_sub(since) >= HOVER_MS {
            *shown = true;
            let _ = at;
            return EditorEvent::Moved;
        }
        EditorEvent::Ignored
    }

    /// The cell a place is drawn at in the last frame, while it is in view.
    fn cell_of(&self, state: &EditorState, at: Spot) -> Option<(u16, u16)> {
        let d = &state.drawn;
        let rows: Vec<Vec<Seg>> = d.rows.iter().map(|r| r.segs.clone()).collect();
        let (r, col) = self.row_of(state, &rows, at);
        rows.get(r)?.iter().any(|s| s.0 == at.0).then_some(())?;
        // The drawn piece of that row the column stands in.
        let k = (r..d.rows.len())
            .take_while(|&k| d.rows[k].segs == rows[r])
            .find(|&k| col < d.rows[k].to)?;
        let x = (col + d.text.x as usize).checked_sub(d.rows[k].left)?;
        Some((x as u16, d.text.y + k as u16))
    }

    /// Draw the layers over the page, after everything else: the completion list under the word it
    /// completes while the editor has focus, and the tooltip over the word the pointer rests on.
    pub fn render_popups(&self, window: Rect, buf: &mut Buffer, state: &EditorState) {
        let window = window.intersection(buf.area);
        if state.focused
            && let Some(c) = &state.completing
            && let Some(at) = self.cell_of(state, c.from)
        {
            complete::draw_list(self.look, window, at, buf, &c.offers, c.chosen);
            return;
        }
        if let Some((p, _, true)) = state.rest
            && let Some(at) = self.spot_at(state, p)
            && let Some(tip) = self.tip_at(state, at, false)
            && let Some(cell) = self.cell_of(state, at)
        {
            complete::draw_tip(self.look, window, cell, buf, &tip);
        }
    }

    /// The place under a cell of the last frame's text.
    fn spot_at(&self, state: &EditorState, p: Position) -> Option<Spot> {
        let d = &state.drawn;
        if !d.text.contains(p) {
            return None;
        }
        let row = d.rows.get((p.y - d.text.y) as usize)?;
        let col = Self::within(row.to, (p.x - d.text.x) as usize + row.left);
        Some(self.spot_in(state, &row.segs, col))
    }

    fn lint_width(&self, marks: &[Mark]) -> u16 {
        if self.variant != EditorVariant::Line && marks.iter().any(|m| m.message.is_some()) {
            crate::cells::cols(16.0)
        } else {
            0
        }
    }

    /// Answer a key while the editor has focus.
    /// Select a place and bring it to the middle of the view at the next frame, the text taking
    /// the focus (`reveal`): [`EditorEvent::Moved`], the app moving its own focus to the editor; a
    /// place the document does not hold is [`EditorEvent::Ignored`]. Call it again to go there
    /// again (the web's new object). A `path` is read in JSON and YAML; elsewhere, or where the
    /// path names no value, a `line` given with it is taken whole.
    pub fn reveal(&self, state: &mut EditorState, to: &Reveal) -> EditorEvent {
        state.join();
        let Some((a, b)) = self.reveal_range(state, to) else {
            return EditorEvent::Ignored;
        };
        state.anchor = (a != b).then_some(a);
        (state.line, state.col) = b;
        state.focused = true;
        state.escaped = false;
        state.completing = None;
        state.snippet = None;
        state.rest = None;
        if let Some(f) = state.find.as_mut() {
            f.focus = None;
        }
        state.scrolled = false;
        state.show = Some((a, true));
        self.unfold_caret(state);
        state.leave();
        EditorEvent::Moved
    }

    /// Where a [`Reveal`] stands in the document, as sokkel-ui's `range` and `pathRange` read it.
    fn reveal_range(&self, state: &EditorState, to: &Reveal) -> Option<(Spot, Spot)> {
        let found = match &to.path {
            Some(path) if self.data_json().is_some() => self.path_range(state, path),
            Some(_) => None,
            None => match (to.line, to.from) {
                (_, None) => None,
                (None, Some(from)) => {
                    let end = state.offset((state.lines.len() - 1, state.lines.last().map_or(0, String::len)));
                    let from = from.min(end);
                    let a = state.spot_of(from);
                    Some((a, state.spot_of(to.to.unwrap_or(from).min(end).max(from)).max(a)))
                }
                (Some(l), Some(from)) if l >= 1 && l <= state.lines.len() => {
                    let a = state.spot(l, from.max(1));
                    let b = match to.to {
                        Some(t) => state.spot(l, t.max(1)),
                        None => (l - 1, state.lines[l - 1].len()),
                    };
                    Some((a, b.max(a)))
                }
                _ => None,
            },
        };
        found.or_else(|| match (to.line, to.from) {
            (Some(l), None) if l >= 1 && l <= state.lines.len() => {
                Some(((l - 1, 0), (l - 1, state.lines[l - 1].len())))
            }
            _ => None,
        })
    }

    /// Where the value at a path is written, its key included; none where the document does not
    /// read or holds no such value.
    fn path_range(&self, state: &EditorState, path: &[String]) -> Option<(Spot, Spot)> {
        let text = state.text();
        let read = if self.data_json()? {
            read::json(&text)
        } else {
            read::yaml(&text, self.yaml_version)
        }
        .ok()?;
        let span = read.spans.get(&crate::schema_form::read::pointer(path))?;
        let from = span.key.map_or(span.from, |k| k.0);
        Some((state.spot_of(from), state.spot_of(span.to)))
    }

    pub fn handle(&self, state: &mut EditorState, key: KeyPress) -> EditorEvent {
        state.join();
        let event = self.handle_here(state, key);
        state.changed(event);
        state.leave();
        event
    }

    fn handle_here(&self, state: &mut EditorState, key: KeyPress) -> EditorEvent {
        state.scrolled = false;
        state.show = None;
        state.rest = None;
        // The app's own keys stand over the editor's while the text has focus.
        if state.find_focus().is_none()
            && let Some(i) = self.keys.iter().position(|b| b.matches(key))
        {
            return EditorEvent::Bound(i);
        }
        if state.find_focus().is_none() {
            if let Some(event) = self.list_key(state, key) {
                self.unfold_caret(state);
                return event;
            }
            if key.ctrl && key.key == Key::Char(' ') {
                return if self.complete(state, true) {
                    EditorEvent::Moved
                } else {
                    EditorEvent::Ignored
                };
            }
        }
        let before = state.lines.len();
        let at = state.span().map_or(state.line, |(a, _)| a.0).min(state.line);
        let caret = (state.line, state.col, state.here().len());
        // The bytes an edit replaces on the caret's line: the selection there, else the caret.
        let edit = state
            .span()
            .filter(|(a, b)| a.0 == b.0 && a.0 == state.line)
            .map_or((state.col, state.col), |(a, b)| (a.1, b.1));
        let completing = state.completing.is_some();
        let event = self.key(state, key);
        if event == EditorEvent::ValueChange
            && let Some((fields, _)) = state.snippet.as_mut()
        {
            // A snippet's fields move with what is typed in them; a line break ends them.
            if state.lines.len() != before || state.line != caret.0 {
                state.snippet = None;
            } else {
                let by = state.lines[caret.0].len() as isize - caret.2 as isize;
                let shift = |x: usize| (x as isize + by).max(0) as usize;
                for f in fields.iter_mut().filter(|f| f.0 == caret.0) {
                    if f.1 >= edit.1 && f.1 > edit.0 {
                        // After the edit: it moves whole.
                        (f.1, f.2) = (shift(f.1), shift(f.2));
                    } else if f.1 <= edit.0 && f.2 >= edit.1 {
                        // Around it: what is typed is the field's.
                        f.2 = shift(f.2).max(f.1);
                    }
                }
            }
        }
        // The list follows what is typed: a character asks again, Backspace narrows an open list,
        // anything else closes it.
        let typed = matches!(key.key, Key::Char(_)) && !key.ctrl;
        if state.find_focus().is_none()
            && event == EditorEvent::ValueChange
            && (typed || completing && key.key == Key::Backspace)
        {
            self.complete(state, false);
        } else if !(event == EditorEvent::Ignored && !typed) {
            state.completing = None;
        }
        if event == EditorEvent::ValueChange && !state.folds.is_empty() {
            // The folds below the edit move with their lines.
            let by = state.lines.len() as isize - before as isize;
            state.folds = state
                .folds
                .iter()
                .filter_map(|&l| {
                    let to = if l <= at { l as isize } else { l as isize + by };
                    (l <= at || to > at as isize).then_some(to as usize)
                })
                .collect();
        }
        if event == EditorEvent::Moved && matches!(key.key, Key::Left | Key::Right) {
            // A folded block is stepped over whole, as CodeMirror's atomic ranges are.
            let caret = (state.line, state.col);
            for &l in &state.folds {
                if let Some(b) = fold::block(self.language, &state.lines, l)
                    && caret > (l, b.from)
                    && caret < b.to
                {
                    (state.line, state.col) = if key.key == Key::Right { b.to } else { (l, b.from) };
                    break;
                }
            }
        }
        self.unfold_caret(state);
        event
    }

    fn key(&self, state: &mut EditorState, key: KeyPress) -> EditorEvent {
        if key.alt {
            return EditorEvent::Ignored;
        }
        state.said = None;
        if self.searches() {
            if state.find_focus().is_some() {
                return self.bar_key(state, key);
            }
            match key.key {
                Key::Char('f') if key.ctrl => {
                    let f = state.find.get_or_insert_with(Find::default);
                    f.open = true;
                    f.focus = Some(FindFocus::Query);
                    f.query_at = f.query.len();
                    return EditorEvent::Moved;
                }
                Key::F(3) => return self.step(state, !key.shift),
                Key::Char('g') if key.ctrl => return self.step(state, true),
                Key::Char('G') if key.ctrl => return self.step(state, false),
                Key::Char('d') if key.ctrl => return state.next_occurrence(),
                _ => {}
            }
        }
        let escaped = std::mem::take(&mut state.escaped);
        let edit = !self.read_only;
        if key.ctrl && !matches!(key.key, Key::Home | Key::End | Key::Left | Key::Right) {
            return match key.key {
                Key::Enter if self.runs => EditorEvent::Run,
                // Ctrl+. folds the block at the caret and Ctrl+Shift+. unfolds it, where the
                // terminal reports them (proposal c89); `>` is what Shift+. types on a US layout.
                Key::Char('.') if self.folds(state) && key.shift => self.unfold_here(state),
                Key::Char('.') if self.folds(state) => self.fold_here(state),
                Key::Char('>') if self.folds(state) => self.unfold_here(state),
                // Every block: Ctrl+, folds them and Ctrl+Shift+, unfolds them, the comma beside
                // the period, where Mod+Alt+. would be an Alt chord (proposal c95).
                Key::Char(',') if self.folds(state) && key.shift => self.unfold_all(state),
                Key::Char(',') if self.folds(state) => self.fold_all(state),
                Key::Char('<') if self.folds(state) => self.unfold_all(state),
                Key::Char('z') if edit => match state.undo.pop() {
                    Some((lines, l, c)) => {
                        state
                            .redo
                            .push((std::mem::replace(&mut state.lines, lines), state.line, state.col));
                        (state.line, state.col, state.anchor) = (l, c, None);
                        EditorEvent::ValueChange
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Char('y') | Key::Char('Z') if edit => match state.redo.pop() {
                    Some((lines, l, c)) => {
                        state
                            .undo
                            .push((std::mem::replace(&mut state.lines, lines), state.line, state.col));
                        (state.line, state.col, state.anchor) = (l, c, None);
                        EditorEvent::ValueChange
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Char('a') => {
                    state.anchor = Some((0, 0));
                    state.line = state.lines.len() - 1;
                    state.col = state.here().len();
                    EditorEvent::Moved
                }
                // CodeMirror's selectLine: the lines the selection touches, a line more each time.
                Key::Char('l') => {
                    let caret = (state.line, state.col);
                    let (a, b) = state.span().unwrap_or((caret, caret));
                    let to = if b.0 + 1 < state.lines.len() {
                        (b.0 + 1, 0)
                    } else {
                        (b.0, state.lines[b.0].len())
                    };
                    state.anchor = Some((a.0, 0));
                    (state.line, state.col) = to;
                    EditorEvent::Moved
                }
                Key::Char('c') => match state.selected() {
                    Some(t) => {
                        state.clip = t;
                        EditorEvent::Copied
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Char('x') if edit => match state.selected() {
                    Some(t) => {
                        state.clip = t;
                        state.keep();
                        state.cut_out();
                        EditorEvent::ValueChange
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Char('v') if edit && !state.clip.is_empty() => {
                    let clip = state.clip.clone();
                    self.paste(state, &clip)
                }
                _ => EditorEvent::Ignored,
            };
        }
        if let Some(moved) = self.movement(state, key) {
            return moved;
        }
        match key.key {
            Key::Escape => {
                state.escaped = true;
                EditorEvent::Escaped
            }
            Key::Tab | Key::BackTab if escaped || self.read_only || self.variant == EditorVariant::Line => {
                EditorEvent::Ignored
            }
            Key::Enter if self.variant == EditorVariant::Line => {
                if self.runs {
                    EditorEvent::Run
                } else {
                    EditorEvent::Ignored
                }
            }
            _ if !edit => EditorEvent::Ignored,
            Key::Enter => {
                state.keep();
                state.cut_out();
                let indent: String = state.here().chars().take_while(|c| *c == ' ').collect();
                let rest = state.lines[state.line].split_off(state.col);
                state.line += 1;
                state.lines.insert(state.line, format!("{indent}{rest}"));
                state.col = indent.len();
                EditorEvent::ValueChange
            }
            Key::Tab => {
                state.keep();
                let lines = state.indent_lines();
                for l in lines.clone() {
                    state.lines[l].insert_str(0, "  ");
                }
                if lines.contains(&state.line) {
                    state.col += 2;
                }
                if let Some(a) = state.anchor.as_mut()
                    && lines.contains(&a.0)
                {
                    a.1 += 2;
                }
                EditorEvent::ValueChange
            }
            Key::BackTab => {
                let lines = state.indent_lines();
                let took: Vec<(usize, usize)> = lines
                    .map(|l| {
                        let n = state.lines[l].len() - state.lines[l].trim_start_matches(' ').len();
                        (l, n.min(2))
                    })
                    .filter(|&(_, n)| n > 0)
                    .collect();
                if took.is_empty() {
                    return EditorEvent::Ignored;
                }
                state.keep();
                for &(l, n) in &took {
                    state.lines[l].replace_range(..n, "");
                    if state.line == l {
                        state.col = state.col.saturating_sub(n);
                    }
                    if let Some(a) = state.anchor.as_mut()
                        && a.0 == l
                    {
                        a.1 = a.1.saturating_sub(n);
                    }
                }
                EditorEvent::ValueChange
            }
            Key::Char(c) if !c.is_control() => {
                state.keep();
                state.cut_out();
                let (l, col) = (state.line, state.col);
                state.lines[l].insert(col, c);
                state.col += c.len_utf8();
                EditorEvent::ValueChange
            }
            Key::Backspace | Key::Delete if state.span().is_some() => {
                state.keep();
                state.cut_out();
                EditorEvent::ValueChange
            }
            Key::Backspace if state.col > 0 => {
                state.keep();
                let from = state.prev();
                let (l, col) = (state.line, state.col);
                state.lines[l].replace_range(from..col, "");
                state.col = from;
                EditorEvent::ValueChange
            }
            Key::Backspace if state.line > 0 => {
                state.keep();
                let here = state.lines.remove(state.line);
                state.line -= 1;
                state.col = state.here().len();
                let l = state.line;
                state.lines[l].push_str(&here);
                EditorEvent::ValueChange
            }
            Key::Delete if state.col < state.here().len() => {
                state.keep();
                let to = state.next();
                let (l, col) = (state.line, state.col);
                state.lines[l].replace_range(col..to, "");
                EditorEvent::ValueChange
            }
            Key::Delete if state.line + 1 < state.lines.len() => {
                state.keep();
                let next = state.lines.remove(state.line + 1);
                let l = state.line;
                state.lines[l].push_str(&next);
                EditorEvent::ValueChange
            }
            _ => EditorEvent::Ignored,
        }
    }

    /// Answer the pointer, where the last frame drew the editor. Over a find bar button it is that
    /// button's hover, over a fold mark the mark's; with Ctrl held the links are underlined. A
    /// press on a bar control focuses it and presses a button or a switch; on a fold mark it folds
    /// or unfolds the block; in the text it puts the caret there (Shift: extends the selection, a
    /// double click: selects the word), a drag selecting, and with Ctrl held on a `[[link]]` it
    /// follows the link ([`EditorEvent::Follow`]). The wheel scrolls three rows, the caret left
    /// where it is until the next key.
    pub fn pointer(&self, state: &mut EditorState, p: Pointer) -> EditorEvent {
        state.join();
        let event = self.pointer_here(state, p);
        state.changed(event);
        state.leave();
        event
    }

    fn pointer_here(&self, state: &mut EditorState, p: Pointer) -> EditorEvent {
        let d = state.drawn.clone();
        let inside = d.area.contains(p.at);
        let held = inside && p.ctrl;
        let bar = d.bar.iter().find(|(_, r)| r.contains(p.at)).map(|b| b.0);
        let drawn_row = (p.at.y >= d.text.y && p.at.y < d.text.bottom())
            .then(|| d.rows.get((p.at.y - d.text.y) as usize))
            .flatten();
        let row = drawn_row.map(|r| &r.segs);
        // A fold mark stands on a row's first piece only.
        let on_fold = d.fold_x.is_some_and(|x| p.at.x == x || p.at.x == x + 1) && drawn_row.is_some_and(|r| r.first);
        let hover = match (bar, row) {
            (
                Some(stop @ (FindFocus::Next | FindFocus::Previous | FindFocus::ReplaceOne | FindFocus::ReplaceAll)),
                _,
            ) => Some(Hovered::Bar(stop)),
            (None, Some(segs)) if on_fold && fold::block(self.language, &state.lines, segs[0].0).is_some() => {
                Some(Hovered::Fold(segs[0].0))
            }
            _ => None,
        };
        let seen = (state.hover, state.held);
        if !matches!(p.kind, PointerKind::ScrollUp | PointerKind::ScrollDown) {
            (state.hover, state.held) = (hover, held && self.follows && !state.large());
        }
        // The pointer resting on the text: its tooltip waits for [`CodeEditor::tick`], and stays
        // while the pointer moves within what it is about.
        let rested = state.rest;
        match p.kind {
            PointerKind::Move if d.text.contains(p.at) => {
                let same = rested.is_some_and(|(q, _, shown)| {
                    q == p.at
                        || shown && {
                            let tip = |q| self.spot_at(state, q).and_then(|s| self.tip_at(state, s, false));
                            tip(q).is_some() && tip(q) == tip(p.at)
                        }
                });
                if !same {
                    state.rest = Some((p.at, None, false));
                }
            }
            PointerKind::ScrollUp | PointerKind::ScrollDown => {}
            _ => state.rest = None,
        }
        let hid = rested.is_some_and(|r| r.2) && !state.rest.is_some_and(|r| r.2);
        let changed = if (state.hover, state.held) != seen || hid {
            EditorEvent::Moved
        } else {
            EditorEvent::Ignored
        };
        let spot = |state: &EditorState| {
            drawn_row.filter(|_| p.at.x >= d.text.x).map(|r| {
                let col = Self::within(r.to, (p.at.x - d.text.x) as usize + r.left);
                self.spot_in(state, &r.segs, col)
            })
        };
        match p.kind {
            PointerKind::Press if inside => {
                state.scrolled = false;
                if let Some(stop) = bar {
                    if let Some(f) = state.find.as_mut() {
                        f.focus = Some(stop);
                    }
                    return match stop {
                        FindFocus::Query | FindFocus::Replace => EditorEvent::Moved,
                        _ => self.bar_key(state, KeyPress::new(Key::Enter)),
                    };
                }
                if let Some(segs) = row
                    && on_fold
                {
                    let l = segs[0].0;
                    if state.folds.contains(&l) {
                        state.folds.retain(|x| *x != l);
                    } else if fold::block(self.language, &state.lines, l).is_some() {
                        state.folds.push(l);
                        let caret = (state.line, state.col);
                        if let Some(b) = fold::block(self.language, &state.lines, l)
                            && caret > (l, b.from)
                            && caret <= b.to
                        {
                            (state.line, state.col, state.anchor) = (l, b.from, None);
                        }
                    }
                    return EditorEvent::Moved;
                }
                let Some(at) = spot(state) else {
                    return changed;
                };
                if p.ctrl
                    && self.follows
                    && !state.large()
                    && self.language == Language::Markdown
                    && let Some(link) = markdown::links(&state.lines[at.0], at.0)
                        .into_iter()
                        .find(|k| k.from <= at.1 && at.1 < k.to)
                {
                    state.followed = Some(link);
                    return EditorEvent::Follow;
                }
                if let Some(f) = state.find.as_mut() {
                    f.focus = None;
                }
                if p.is_double() {
                    let line = &state.lines[at.0];
                    let start = line[..at.1]
                        .char_indices()
                        .rev()
                        .take_while(|c| is_word(c.1))
                        .last()
                        .map_or(at.1, |c| c.0);
                    let end = at.1
                        + line[at.1..]
                            .chars()
                            .take_while(|c| is_word(*c))
                            .map(char::len_utf8)
                            .sum::<usize>();
                    state.anchor = (start < end).then_some((at.0, start));
                    (state.line, state.col) = (at.0, end);
                } else {
                    if p.shift {
                        state.anchor.get_or_insert((state.line, state.col));
                    } else {
                        state.anchor = Some(at);
                    }
                    (state.line, state.col) = at;
                    state.dragging = true;
                }
                self.unfold_caret(state);
                EditorEvent::Moved
            }
            PointerKind::Drag if state.dragging => {
                let Some(at) = spot(state) else {
                    return changed;
                };
                (state.line, state.col) = at;
                self.unfold_caret(state);
                EditorEvent::Moved
            }
            PointerKind::Release => {
                state.dragging = false;
                changed
            }
            PointerKind::ScrollUp | PointerKind::ScrollDown if inside => {
                let rows = self.rows(state);
                let pieces = self.pieces(state, &rows);
                let (r, _) = self.row_of(state, &rows, (state.top, 0));
                let first = pieces.partition_point(|p| p.row < r);
                let top = (first + state.top_part).min(pieces.len().saturating_sub(1));
                let to = if p.kind == PointerKind::ScrollUp {
                    top.saturating_sub(3)
                } else {
                    (top + 3).min(pieces.len().saturating_sub(d.text.height as usize).max(top))
                };
                if to == top {
                    return EditorEvent::Ignored;
                }
                state.top = rows[pieces[to].row][0].0;
                state.top_part = to - pieces.partition_point(|p| p.row < pieces[to].row);
                state.scrolled = true;
                state.show = None;
                EditorEvent::Moved
            }
            _ => changed,
        }
    }

    /// The caret's moves, Shift extending the selection from where it stood. Without Shift a
    /// selection goes, Left and Right putting the caret at its start or its end.
    fn movement(&self, state: &mut EditorState, key: KeyPress) -> Option<EditorEvent> {
        use Key::{Down, End, Home, Left, PageDown, PageUp, Right, Up};
        if !matches!(key.key, Left | Right | Up | Down | PageUp | PageDown | Home | End) {
            return None;
        }
        let before = (state.span(), state.line, state.col);
        let span = state.span();
        if key.shift {
            if span.is_none() {
                state.anchor = Some((state.line, state.col));
            }
        } else {
            state.anchor = None;
            if let Some((a, b)) = span
                && !key.ctrl
                && matches!(key.key, Left | Right)
            {
                (state.line, state.col) = if key.key == Left { a } else { b };
                return Some(EditorEvent::Moved);
            }
        }
        match (key.ctrl, key.key) {
            (true, Home) => (state.line, state.col) = (0, 0),
            (true, End) => {
                state.line = state.lines.len() - 1;
                state.col = state.here().len();
            }
            (true, Left) => state.word_step(false),
            (true, Right) => state.word_step(true),
            (_, Left) if state.col > 0 => state.col = state.prev(),
            (_, Left) if state.line > 0 => {
                state.line -= 1;
                state.col = state.here().len();
            }
            (_, Right) if state.col < state.here().len() => state.col = state.next(),
            (_, Right) if state.line + 1 < state.lines.len() => (state.line, state.col) = (state.line + 1, 0),
            (_, Home | End) if !state.folds.is_empty() || self.wraps() => {
                // The drawn row's ends: where a folded row's first line starts, or its last piece
                // ends; a wrapped row's piece from its first cell to its last.
                let rows = self.rows(state);
                let pieces = self.pieces(state, &rows);
                let (r, col) = self.row_of(state, &rows, (state.line, state.col));
                let piece = pieces[piece_of(&pieces, r, col)];
                let (first, last) = (rows[r][0], rows[r][rows[r].len() - 1]);
                if key.key == End && !piece.last() {
                    (state.line, state.col) = self.spot_in(state, &rows[r], piece.to.saturating_sub(1));
                } else if key.key == Home && piece.from > 0 {
                    (state.line, state.col) = self.spot_in(state, &rows[r], piece.from);
                } else if key.key == End {
                    (state.line, state.col) = (last.0, last.2);
                } else {
                    let line = &state.lines[first.0];
                    let indent = line.len() - line.trim_start().len();
                    let at = if (state.line, state.col) == (first.0, indent) {
                        0
                    } else {
                        indent
                    };
                    (state.line, state.col) = (first.0, at);
                }
            }
            (_, Up) if !state.folds.is_empty() || self.wraps() => self.vertical_rows(state, -1),
            (_, Down) if !state.folds.is_empty() || self.wraps() => self.vertical_rows(state, 1),
            (_, PageUp) if !state.folds.is_empty() || self.wraps() => self.vertical_rows(state, -10),
            (_, PageDown) if !state.folds.is_empty() || self.wraps() => self.vertical_rows(state, 10),
            (_, Up) if state.line > 0 => state.vertical(state.line - 1),
            (_, Down) if state.line + 1 < state.lines.len() => state.vertical(state.line + 1),
            (_, PageUp) => state.vertical(state.line.saturating_sub(10)),
            (_, PageDown) => state.vertical(state.line + 10),
            (_, Home) => {
                // To the indent's end, then the line's start.
                let indent = state.here().len() - state.here().trim_start().len();
                state.col = if state.col == indent { 0 } else { indent };
            }
            (_, End) => state.col = state.here().len(),
            _ => {}
        }
        Some(if (state.span(), state.line, state.col) == before {
            EditorEvent::Ignored
        } else {
            EditorEvent::Moved
        })
    }

    /// F3 or Ctrl+G and their Shift: the next or the previous match; with no query, the bar.
    fn step(&self, state: &mut EditorState, forward: bool) -> EditorEvent {
        if state.find.as_ref().is_none_or(|f| f.query.is_empty()) {
            let f = state.find.get_or_insert_with(Find::default);
            f.open = true;
            f.focus = Some(FindFocus::Query);
            return EditorEvent::Moved;
        }
        if state.find_step(forward) {
            EditorEvent::Moved
        } else {
            EditorEvent::Ignored
        }
    }

    /// The find bar's stops, in Tab order: replace's three only where the text is editable.
    fn stops(&self) -> Vec<FindFocus> {
        use FindFocus::*;
        let mut s = vec![Query, Next, Previous, MatchCase, Regexp, ByWord];
        if !self.read_only {
            s.extend([Replace, ReplaceOne, ReplaceAll]);
        }
        s.push(Close);
        s
    }

    /// A key while the find bar has focus.
    fn bar_key(&self, state: &mut EditorState, key: KeyPress) -> EditorEvent {
        let Some(at) = state.find_focus() else {
            return EditorEvent::Ignored;
        };
        let stops = self.stops();
        let press = matches!(key.key, Key::Enter | Key::Char(' ')) && !key.ctrl;
        match key.key {
            Key::Escape => {
                state.shut_find();
                return EditorEvent::Moved;
            }
            // Through the bar's controls in their order, not round it: Tab from the close goes into
            // the text, which follows the bar; Shift+Tab from the query field leaves the editor
            // backward, the bar staying open.
            Key::Tab | Key::BackTab => {
                let i = stops.iter().position(|s| *s == at).unwrap_or(0);
                let to = if key.key == Key::Tab {
                    stops.get(i + 1).copied()
                } else if i == 0 {
                    if let Some(f) = state.find.as_mut() {
                        f.focus = None;
                    }
                    return EditorEvent::Ignored;
                } else {
                    Some(stops[i - 1])
                };
                if let Some(f) = state.find.as_mut() {
                    f.focus = to;
                }
                return EditorEvent::Moved;
            }
            Key::F(3) => return self.step(state, !key.shift),
            Key::Char('g') if key.ctrl => return self.step(state, true),
            Key::Char('G') if key.ctrl => return self.step(state, false),
            Key::Char('f') if key.ctrl => {
                if let Some(f) = state.find.as_mut() {
                    f.focus = Some(FindFocus::Query);
                }
                return EditorEvent::Moved;
            }
            _ => {}
        }
        match at {
            FindFocus::Query if key.key == Key::Enter => self.step(state, !key.shift),
            FindFocus::Replace if key.key == Key::Enter => self.replace_one(state),
            FindFocus::Query | FindFocus::Replace => {
                let Some(f) = state.find.as_mut() else {
                    return EditorEvent::Ignored;
                };
                let (text, caret) = if at == FindFocus::Query {
                    (&mut f.query, &mut f.query_at)
                } else {
                    (&mut f.replace, &mut f.replace_at)
                };
                if field_key(text, caret, key) {
                    EditorEvent::Moved
                } else {
                    EditorEvent::Ignored
                }
            }
            _ if !press => EditorEvent::Ignored,
            FindFocus::Next => self.step(state, true),
            FindFocus::Previous => self.step(state, false),
            FindFocus::MatchCase | FindFocus::Regexp | FindFocus::ByWord => {
                if let Some(f) = state.find.as_mut() {
                    match at {
                        FindFocus::MatchCase => f.case = !f.case,
                        FindFocus::Regexp => f.regexp = !f.regexp,
                        _ => f.word = !f.word,
                    }
                }
                EditorEvent::Moved
            }
            FindFocus::ReplaceOne => self.replace_one(state),
            FindFocus::ReplaceAll => self.replace_all(state),
            FindFocus::Close => {
                state.shut_find();
                EditorEvent::Moved
            }
        }
    }

    /// Replace the current match (the selection, where it is one) and go on to the next; with no
    /// current match, go to the next.
    fn replace_one(&self, state: &mut EditorState) -> EditorEvent {
        if self.read_only {
            return EditorEvent::Ignored;
        }
        if let Some((a, b)) = state.span()
            && state.matches().contains(&(a, b))
        {
            let with = state.replacement(a, b);
            state.keep();
            state.cut_out();
            state.put(&with);
            state.find_step(true);
            return EditorEvent::ValueChange;
        }
        self.step(state, true)
    }

    /// Replace every match, one step in the history, and say how many.
    fn replace_all(&self, state: &mut EditorState) -> EditorEvent {
        let all = state.matches();
        if self.read_only || all.is_empty() {
            return EditorEvent::Ignored;
        }
        let with: Vec<String> = all.iter().map(|&(a, b)| state.replacement(a, b)).collect();
        state.keep();
        // A match or a replacement may hold line breaks: the document is put together again.
        let mut text = state.text();
        for (&(a, b), with) in all.iter().zip(&with).rev() {
            let (a, b) = (state.offset(a), state.offset(b));
            text.replace_range(a..b, with);
        }
        state.lines = text.split('\n').map(String::from).collect();
        state.anchor = None;
        state.line = state.line.min(state.lines.len() - 1);
        state.col = EditorState::fit(&state.lines[state.line], state.col);
        state.said = Some(self.words.replaced.replace('$', &all.len().to_string()));
        EditorEvent::ValueChange
    }

    /// Text pasted at the caret, in place of the selection; in the line variant a line break
    /// becomes a space.
    pub fn paste(&self, state: &mut EditorState, text: &str) -> EditorEvent {
        state.join();
        let event = self.paste_here(state, text);
        state.changed(event);
        state.leave();
        event
    }

    fn paste_here(&self, state: &mut EditorState, text: &str) -> EditorEvent {
        if text.is_empty() {
            return EditorEvent::Ignored;
        }
        if let Some(f) = state.find.as_mut().filter(|f| f.open)
            && let Some(at @ (FindFocus::Query | FindFocus::Replace)) = f.focus
        {
            let line: String = text.chars().filter(|c| !c.is_control()).collect();
            let (t, c) = if at == FindFocus::Query {
                (&mut f.query, &mut f.query_at)
            } else {
                (&mut f.replace, &mut f.replace_at)
            };
            t.insert_str(*c, &line);
            *c += line.len();
            return EditorEvent::Moved;
        }
        if self.read_only {
            return EditorEvent::Ignored;
        }
        let mut text = text.replace("\r\n", "\n");
        if self.variant == EditorVariant::Line {
            text = text.replace('\n', " ");
        }
        let text: String = text.chars().filter(|&c| c == '\n' || !c.is_control()).collect();
        state.keep();
        state.cut_out();
        state.put(&text);
        EditorEvent::ValueChange
    }

    /// The bracket beside the caret (the one before it first) and its partner, while both are
    /// brackets the language reads; nothing for one with no partner.
    fn bracket_pair(&self, state: &EditorState) -> Option<(Spot, Spot)> {
        let here = brackets(self.language, state.here());
        let before = (state.col > 0)
            .then(|| state.prev())
            .and_then(|p| here.iter().find(|b| b.0 == p));
        let after = here.iter().find(|b| b.0 == state.col);
        before
            .into_iter()
            .chain(after)
            .find_map(|&(at, c)| Some(((state.line, at), self.partner(state, (state.line, at), c)?)))
    }

    fn partner(&self, state: &EditorState, at: Spot, c: u8) -> Option<Spot> {
        let (open, close) = match c {
            b'(' | b')' => (b'(', b')'),
            b'[' | b']' => (b'[', b']'),
            _ => (b'{', b'}'),
        };
        let forward = c == open;
        let mut depth = 0usize;
        let mut seen = 0usize;
        let lines: Box<dyn Iterator<Item = usize>> = if forward {
            Box::new(at.0..state.lines.len())
        } else {
            Box::new((0..=at.0).rev())
        };
        for l in lines {
            let mut bs = brackets(self.language, &state.lines[l]);
            if !forward {
                bs.reverse();
            }
            for (i, b) in bs {
                let past = if forward {
                    l > at.0 || i > at.1
                } else {
                    l < at.0 || i < at.1
                };
                if !past || (b != open && b != close) {
                    continue;
                }
                if (b == close) == forward {
                    if depth == 0 {
                        return Some((l, i));
                    }
                    depth -= 1;
                } else {
                    depth += 1;
                }
            }
            seen += state.lines[l].len() + 1;
            if seen > BRACKET_REACH {
                return None;
            }
        }
        None
    }

    /// The find bar's pieces laid out in a width: each stop at a row and a column from the bar's
    /// start and its width, wrapping as the web's flex does; the close at the first row's end.
    fn bar_layout(&self, width: u16) -> Vec<(FindFocus, u16, u16, u16)> {
        let mut out = Vec::new();
        let limit = width.saturating_sub(4);
        let (mut row, mut x) = (0u16, 1u16);
        for stop in self.stops() {
            if stop == FindFocus::Close {
                out.push((stop, 0, width.saturating_sub(2), 1));
                continue;
            }
            let w = match stop {
                FindFocus::Query | FindFocus::Replace => FIND_FIELD.min(limit / 3).max(12).min(limit.saturating_sub(1)),
                FindFocus::MatchCase | FindFocus::Regexp | FindFocus::ByWord => {
                    self.check_lead() + text::width(self.check_word(stop)) as u16
                }
                _ => text::width(self.button_word(stop)) as u16 + 2,
            };
            if x > 1 && x + w > limit {
                row += 1;
                x = 1;
            }
            out.push((stop, row, x, w));
            x += w + 1;
        }
        out
    }

    /// A switch's box and the column after it, before its words.
    fn check_lead(&self) -> u16 {
        text::width(self.look.glyphs().checkbox_off) as u16 + 1
    }

    fn check_word(&self, stop: FindFocus) -> &str {
        match stop {
            FindFocus::MatchCase => &self.words.match_case,
            FindFocus::Regexp => &self.words.regexp,
            _ => &self.words.by_word,
        }
    }

    fn button_word(&self, stop: FindFocus) -> &str {
        let w = &self.words;
        match stop {
            FindFocus::Next => &w.next,
            FindFocus::Previous => &w.previous,
            FindFocus::ReplaceOne => &w.replace_one,
            _ => &w.replace_all,
        }
    }

    /// Draw the find bar in its rows; the caret's place where a field of it has focus.
    fn draw_bar(&self, area: Rect, buf: &mut Buffer, state: &EditorState) -> Option<Position> {
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let f = state.find.as_ref()?;
        let panel = "code-editor.base.rest.searchPanel";
        let ground = look.paint(panel, "ground").unwrap_or_else(|| look.color("muted"));
        let ink = look.paint(panel, "ink").unwrap_or_else(|| look.color("foreground"));
        let on = Style::new().bg(t(ground)).fg(t(ink));
        buf.set_style(area, on);
        let quiet = look.token("muted-foreground");
        let ring = look.token("ring");
        let mut caret = None;
        for (stop, row, x, w) in self.bar_layout(area.width) {
            if row >= area.height {
                continue;
            }
            let (x, y) = (area.x + x, area.y + row);
            let focused = f.focus == Some(stop);
            let ring_beside = |buf: &mut Buffer| {
                if bare {
                    buf.set_style(Rect::new(x, y, w, 1), Style::new().add_modifier(Modifier::REVERSED));
                } else {
                    buf[(x - 1, y)].set_symbol(glyphs.ring_start).set_fg(ring);
                    buf[(x + w, y)].set_symbol(glyphs.ring_end).set_fg(ring);
                }
            };
            match stop {
                FindFocus::Query | FindFocus::Replace => {
                    let (words, at, hint) = if stop == FindFocus::Query {
                        (&f.query, f.query_at, &self.words.find)
                    } else {
                        (&f.replace, f.replace_at, &self.words.replace)
                    };
                    let key = if focused {
                        "code-editor.base.focus.searchField"
                    } else {
                        "code-editor.base.rest.searchField"
                    };
                    let paint = |field: &str, token: &str| look.paint(key, field).unwrap_or_else(|| look.color(token));
                    let field = Style::new().bg(t(paint("ground", "background")));
                    let edge = t(paint("edge", if focused { "ring" } else { "input" }));
                    let typed = t(paint("ink", "foreground"));
                    let hint_ink = t(paint("placeholder", "muted-foreground"));
                    buf.set_style(Rect::new(x, y, w, 1), field);
                    buf[(x, y)].set_symbol(glyphs.edge_start).set_style(field.fg(edge));
                    buf[(x + w - 1, y)]
                        .set_symbol(glyphs.edge_end)
                        .set_style(field.fg(edge));
                    let room = w.saturating_sub(4) as usize;
                    if words.is_empty() {
                        buf.set_stringn(
                            x + 2,
                            y,
                            hint,
                            room,
                            TextRole::Body.style(look).patch(field).fg(hint_ink),
                        );
                    } else {
                        let before = text::width(&words[..at]);
                        let skip = before.saturating_sub(room.saturating_sub(1));
                        let mut col = 0usize;
                        let st = TextRole::Body.style(look).patch(field).fg(typed);
                        let mut b4 = [0u8; 4];
                        for ch in words.chars() {
                            let cw = text::char_width(ch);
                            if col >= skip && col + cw <= skip + room {
                                buf[(x + 2 + (col - skip) as u16, y)]
                                    .set_symbol(ch.encode_utf8(&mut b4))
                                    .set_style(st);
                            }
                            col += cw;
                        }
                        if focused {
                            caret = Some(Position::new(x + 2 + (before - skip) as u16, y));
                        }
                    }
                    if focused && caret.is_none() {
                        caret = Some(Position::new(x + 2, y));
                    }
                }
                FindFocus::MatchCase | FindFocus::Regexp | FindFocus::ByWord => {
                    let checked = match stop {
                        FindFocus::MatchCase => f.case,
                        FindFocus::Regexp => f.regexp,
                        _ => f.word,
                    };
                    let mark = if checked {
                        glyphs.checkbox_on
                    } else {
                        glyphs.checkbox_off
                    };
                    buf.set_string(x, y, mark, on);
                    buf.set_string(
                        x + self.check_lead(),
                        y,
                        self.check_word(stop),
                        TextRole::Body.style(look).patch(on),
                    );
                    if focused {
                        ring_beside(buf);
                    }
                }
                FindFocus::Close => {
                    buf.set_string(x, y, glyphs.close, on.fg(quiet));
                    if focused {
                        ring_beside(buf);
                    }
                }
                _ => {
                    // A one-row control in searchButton's paint: its edge in the padding column at
                    // each end, its phrase between; accent under the pointer.
                    let key = "code-editor.base.rest.searchButton";
                    let hovered = state.hover == Some(Hovered::Bar(stop));
                    let ground = hovered
                        .then(|| look.paint("code-editor.base.hover.searchButton", "ground"))
                        .flatten()
                        .or_else(|| look.paint(key, "ground"))
                        .unwrap_or_else(|| look.color("background"));
                    let edge = look.paint(key, "edge").unwrap_or_else(|| look.color("border"));
                    let ink = look.paint(key, "ink").unwrap_or_else(|| look.color("foreground"));
                    let face = Style::new().bg(t(ground));
                    buf.set_style(Rect::new(x, y, w, 1), face);
                    let (start, end) = if bare {
                        (glyphs.bare_start, glyphs.bare_end)
                    } else {
                        (glyphs.edge_start, glyphs.edge_end)
                    };
                    buf[(x, y)].set_symbol(start).set_style(face.fg(t(edge)));
                    buf[(x + w - 1, y)].set_symbol(end).set_style(face.fg(t(edge)));
                    let mut label = TextRole::Badge.style(look).patch(face).fg(t(ink));
                    if bare && focused {
                        label = label.add_modifier(Modifier::REVERSED);
                    }
                    buf.set_stringn(x + 1, y, self.button_word(stop), w.saturating_sub(2) as usize, label);
                    if focused && !bare {
                        ring_beside(buf);
                    }
                }
            }
        }
        caret
    }

    /// The find bar's rows in a width: its pieces' rows, then the rule under it.
    fn bar_rows(&self, state: &EditorState, width: u16) -> u16 {
        if !self.searches() || !state.find_open() {
            return 0;
        }
        self.bar_layout(width).iter().map(|p| p.1 + 1).max().unwrap_or(1)
    }
}

/// A key in one of the find bar's fields: the caret's moves and the editing keys.
fn field_key(text: &mut String, at: &mut usize, key: KeyPress) -> bool {
    if key.ctrl {
        return false;
    }
    let prev = |t: &str, a: usize| t[..a].char_indices().last().map_or(0, |(i, _)| i);
    let next = |t: &str, a: usize| t[a..].chars().next().map_or(a, |c| a + c.len_utf8());
    match key.key {
        Key::Char(c) if !c.is_control() => {
            text.insert(*at, c);
            *at += c.len_utf8();
        }
        Key::Backspace if *at > 0 => {
            let p = prev(text, *at);
            text.replace_range(p..*at, "");
            *at = p;
        }
        Key::Delete if *at < text.len() => {
            let n = next(text, *at);
            text.replace_range(*at..n, "");
        }
        Key::Left if *at > 0 => *at = prev(text, *at),
        Key::Right if *at < text.len() => *at = next(text, *at),
        Key::Home => *at = 0,
        Key::End => *at = text.len(),
        _ => return false,
    }
    true
}

impl StatefulWidget for &CodeEditor<'_> {
    type State = EditorState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut EditorState) {
        state.join();
        state.leave();
        let area = area.intersection(buf.area);
        state.cursor_at = None;
        state.drawn = Drawn::default();
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let focus = state.focused;
        let area = if self.variant == EditorVariant::Line {
            Rect { height: 1, ..area }
        } else {
            area
        };
        let box_state = match (
            self.invalid && self.variant != EditorVariant::Pane,
            focus,
            self.read_only,
        ) {
            (true, true, _) => "invalid+focus",
            (true, false, _) => "invalid",
            (false, _, true) if self.variant != EditorVariant::Pane => "readOnly",
            (false, true, _) => "focus",
            _ => "rest",
        };
        let bk = format!("code-editor.base.{box_state}.box");
        let page = look.color("background");
        let ground = if self.variant == EditorVariant::Pane {
            page
        } else {
            look.paint(&bk, "ground").unwrap_or(page)
        };
        let edge = look.paint(&bk, "edge").unwrap_or(ground);
        let base = Style::new().bg(t(ground));
        buf.set_style(area, base);
        let edged = self.variant != EditorVariant::Pane;
        if edged {
            for y in area.y..area.bottom() {
                buf[(area.x, y)]
                    .set_symbol(glyphs.edge_start)
                    .set_style(base.fg(t(edge)));
                buf[(area.right() - 1, y)]
                    .set_symbol(glyphs.edge_end)
                    .set_style(base.fg(t(edge)));
            }
        }
        let inner_x = area.x + u16::from(edged);
        let inner_w = area.width.saturating_sub(2 * u16::from(edged));

        // The find bar over the text, and the rule under it, while a row of text is left.
        let bar = self.bar_rows(state, inner_w).min(area.height.saturating_sub(1));
        let rule = u16::from(bar > 0 && area.height > bar + 1);
        let text_y = area.y + bar + rule;
        let rows = (area.height - bar - rule) as usize;
        let text_focus = focus && state.find_focus().is_none();

        let marks = self.all_marks(state);
        let lint = self.lint_width(&marks);
        let gutter = self.gutter_width(state);
        let fold_w = self.fold_width(state);
        let text_x = inner_x + lint + gutter + fold_w + 1;
        let text_room = (inner_x + inner_w).saturating_sub(text_x + 1) as usize;

        // The rows as drawn, folded blocks joined into their first row; keep the caret's in view
        // unless the wheel has just moved it.
        self.unfold_caret(state);
        let wrapping = self.wraps() && text_room > 0;
        state.wrap_room = if wrapping { text_room } else { 0 };
        let all = self.rows(state);
        let pieces = self.pieces(state, &all);
        let (caret_row, caret_col) = self.row_of(state, &all, (state.line, state.col));
        let caret_piece = piece_of(&pieces, caret_row, caret_col);
        let top_row = all
            .iter()
            .position(|s| s.last().is_some_and(|l| l.0 >= state.top))
            .unwrap_or(0);
        let top_first = pieces.partition_point(|p| p.row < top_row);
        let mut top = (top_first + state.top_part).min(pieces.len().saturating_sub(1));
        if pieces.get(top).is_none_or(|p| p.row != top_row) {
            top = top_first;
        }
        // A place shown in the caret's stead (`reveal`, Ctrl+D): to the middle once, then kept in
        // view, as the caret is.
        let shown = state.show.map(|(at, middle)| {
            let l = at.0.min(state.lines.len() - 1);
            let at = (l, EditorState::fit(&state.lines[l], at.1));
            let (r, c) = self.row_of(state, &all, at);
            (at, piece_of(&pieces, r, c), c, middle)
        });
        let (kept_piece, kept_col) = shown.map_or((caret_piece, caret_col), |s| (s.1, s.2));
        if let Some((at, piece, _, true)) = shown {
            top = piece
                .saturating_sub(rows.saturating_sub(1) / 2)
                .min(pieces.len().saturating_sub(rows));
            state.show = Some((at, false));
        } else if !state.scrolled || shown.is_some() {
            if kept_piece < top {
                top = kept_piece;
            } else if kept_piece >= top + rows {
                top = kept_piece + 1 - rows;
            }
        }
        state.top = all[pieces[top].row][0].0;
        state.top_part = top - pieces.partition_point(|p| p.row < pieces[top].row);
        // A line cut at either side shows the ellipsis there, from its padding column inward; the
        // caret keeps clear of it (ASCII's is three columns). A wrapped line is never cut.
        let ell = glyphs.ellipsis;
        let ell_in = text::width(ell).saturating_sub(1);
        if wrapping {
            state.left = 0;
        } else if kept_col < state.left + if state.left > 0 { ell_in } else { 0 } {
            state.left = kept_col.saturating_sub(ell_in);
        } else if text_room > ell_in && kept_col >= state.left + text_room - ell_in {
            state.left = kept_col + 1 - (text_room - ell_in);
        }
        // The tokens, carried from line to line as the language reads them, and with bracket
        // colors each bracket's depth, counted from the document's start over the brackets that
        // are structure (CodeMirror's bracketMarks).
        let shown_to = pieces
            .get((top + rows).min(pieces.len()).saturating_sub(1))
            .and_then(|p| all[p.row].last())
            .map_or(0, |s| s.0);
        let lexed = lex(self.language, &state.lines, shown_to);
        let plain = state.large();
        let mut depths: Vec<Vec<(usize, usize)>> = Vec::new();
        if self.bracket_colors && !plain {
            let mut depth = 0usize;
            for (l, line) in state.lines.iter().enumerate().take(shown_to + 1) {
                let found = if matches!(self.language, Language::Text | Language::Markdown) {
                    brackets(self.language, line)
                } else {
                    brackets_in(line, &lexed[l])
                };
                depths.push(
                    found
                        .into_iter()
                        .map(|(i, c)| {
                            let opens = b"([{".contains(&c);
                            if !opens {
                                depth = depth.saturating_sub(1);
                            }
                            let at = (i, depth % BRACKET_DEPTHS);
                            if opens {
                                depth += 1;
                            }
                            at
                        })
                        .collect(),
                );
            }
        }
        let bracket_inks = [
            look.paint("code-editor.base.rest.bracket", "ink")
                .unwrap_or_else(|| look.color("code-bracket-1")),
            look.color("code-bracket-2"),
            look.color("code-bracket-3"),
        ];
        let guides = self.indent_guides && !plain;
        let guide_ink = look
            .paint("code-editor.base.rest.indentGuide", "rule")
            .unwrap_or_else(|| look.color("border"));
        let guide = look.box_glyphs("radius-control").down;
        let ph = self.placeholder_width();

        let gk = |s: &str| format!("code-editor.base.{s}.gutter");
        let gutter_ground = look.paint(&gk("rest"), "ground").unwrap_or(ground);
        let gutter_ink = look
            .paint(&gk("rest"), "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let gutter_lit = look.paint(&gk("focus"), "ink").unwrap_or(gutter_ink);
        let fold_ink = look
            .paint("code-editor.base.rest.foldGutter", "ink")
            .unwrap_or(gutter_ink);
        let fold_lit = look
            .paint("code-editor.base.hover.foldGutter", "ink")
            .unwrap_or(gutter_lit);
        let shaded = match self.active_line {
            ActiveLine::Off => false,
            ActiveLine::On => text_focus,
            ActiveLine::Always => true,
        } && self.variant != EditorVariant::Line;
        let active = look
            .paint(
                if text_focus {
                    "code-editor.base.focus.activeLine"
                } else {
                    "code-editor.base.always.activeLine"
                },
                "ground",
            )
            .unwrap_or(ground);
        let text_ink = look
            .paint("code-editor.base.rest.text", "ink")
            .unwrap_or_else(|| look.color("foreground"));
        let empty = state.lines.len() == 1 && state.lines[0].is_empty();
        let fenced = if self.language == Language::Markdown {
            markdown::fenced(&state.lines)
        } else {
            Vec::new()
        };
        let underline_links = state.held && self.follows && self.language == Language::Markdown;
        let placeholder_ground = look
            .paint("code-editor.base.rest.foldPlaceholder", "ground")
            .unwrap_or_else(|| look.color("muted"));
        let placeholder_ink = look
            .paint("code-editor.base.rest.foldPlaceholder", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));

        // The selection, the bracket pair and the find bar's matches.
        let span = state.span();
        let selection = look
            .paint("code-editor.base.rest.selection", "ground")
            .unwrap_or_else(|| look.color("accent"));
        let pair = if text_focus { self.bracket_pair(state) } else { None };
        let paired = look
            .paint("code-editor.base.focus.matchingBracket", "ground")
            .unwrap_or(selection);
        let pair_ring = look
            .ring("code-editor.base.focus.matchingBracket", "ring")
            .unwrap_or(selection);
        let matches = if self.searches() && state.find_open() {
            state.matches()
        } else {
            Vec::new()
        };
        // A match on its own ground; the current one (the selection it is) on its selected
        // ground. Where no ground tells them (sixteen colors, where a match keeps the plain ground,
        // and no color) a match is underlined in warning's index too.
        let match_ground = look.paint("code-editor.base.rest.searchMatch", "ground");
        let current_ground = look.paint("code-editor.base.selected.searchMatch", "ground");
        let found = look.token("warning");
        let underline_found = matches!(look.depth(), Depth::Ansi16 | Depth::None);
        let selected = |s: Spot| span.is_some_and(|(a, b)| s >= a && s < b);
        // A selected cell on its mark's ground. In sixteen colors a line already in reverse video
        // (the focused active line, a line mark) draws it plain, so it still stands out.
        let sixteen = look.depth() == Depth::Ansi16;
        let lit = |st: Style, g: Rgba, line: Rgba| {
            if sixteen && t(line) == t(g) {
                return st.bg(ratatui::style::Color::Reset);
            }
            let st = st.bg(t(g));
            if bare { st.add_modifier(Modifier::REVERSED) } else { st }
        };

        let mut drawn_rows = Vec::new();
        for r in 0..rows {
            let y = text_y + r as u16;
            let Some(&piece) = pieces.get(top + r) else {
                break;
            };
            let ri = piece.row;
            let segs = &all[ri];
            let first = piece.from == 0;
            let k = segs[0].0;
            let kl = segs[segs.len() - 1].0;
            let line_mark = marks
                .iter()
                .filter(|m| m.line == k + 1 && m.range.is_none())
                .map(|m| m.tone)
                .max();
            let mut lg = ground;
            if shaded && ri == caret_row {
                lg = active;
            }
            if let Some(tone) = line_mark {
                lg = look
                    .paint(&format!("code-editor.base.{}.lineMark", tone.key()), "ground")
                    .unwrap_or(lg);
            }
            let row = Rect::new(inner_x + lint + gutter, y, inner_w.saturating_sub(lint + gutter), 1);
            buf.set_style(row, Style::new().bg(t(lg)));
            // The lint gutter: a dot in the worst tone of the line's marks with a message.
            if lint > 0 {
                let r = Rect::new(inner_x, y, lint, 1);
                buf.set_style(r, Style::new().bg(t(gutter_ground)));
                if let Some(tone) = marks
                    .iter()
                    .filter(|_| first)
                    .filter(|m| m.line == k + 1 && m.message.is_some())
                    .map(|m| m.tone)
                    .max()
                {
                    let dot = look
                        .paint(&format!("code-editor.base.{}.lintDot", tone.key()), "ground")
                        .unwrap_or(text_ink);
                    buf.set_string(
                        inner_x,
                        y,
                        glyphs.status_dot,
                        Style::new().bg(t(gutter_ground)).fg(t(dot)),
                    );
                }
            }
            if gutter > 0 {
                let g = Rect::new(inner_x + lint, y, gutter, 1);
                buf.set_style(g, Style::new().bg(t(gutter_ground)));
                // A wrapped line's number stands on its first row only.
                let n = if first { (k + 1).to_string() } else { String::new() };
                let lit = ri == caret_row && (shaded || text_focus);
                let ink = if lit { gutter_lit } else { gutter_ink };
                buf.set_string(
                    g.right() - 1 - n.len() as u16,
                    y,
                    &n,
                    Style::new().bg(t(gutter_ground)).fg(t(ink)),
                );
            }
            // The fold gutter: the open block's mark, or the folded one's.
            if fold_w > 0 {
                let fx = inner_x + lint + gutter;
                buf.set_style(Rect::new(fx, y, fold_w, 1), Style::new().bg(t(gutter_ground)));
                let mark = if !first {
                    None
                } else if state.folds.contains(&k) && segs.len() > 1 {
                    Some(glyphs.chevron)
                } else if fold::block(self.language, &state.lines, k).is_some() {
                    Some(glyphs.chevron_down)
                } else {
                    None
                };
                if let Some(mark) = mark {
                    let ink = if state.hover == Some(Hovered::Fold(k)) {
                        fold_lit
                    } else {
                        fold_ink
                    };
                    buf.set_string(fx, y, mark, Style::new().bg(t(gutter_ground)).fg(t(ink)));
                }
            }
            if empty {
                if let Some(p) = &self.placeholder {
                    let pi = look
                        .paint("code-editor.base.rest.placeholder", "ink")
                        .unwrap_or_else(|| look.color("muted-foreground"));
                    buf.set_stringn(text_x, y, p, text_room, TextRole::Body.style(look).bg(t(lg)).fg(t(pi)));
                }
                continue;
            }
            let wide: usize = segs
                .iter()
                .map(|&(l, a, b)| text::width(&state.lines[l][a..b]))
                .sum::<usize>()
                + ph * (segs.len() - 1);
            // The cells shown: a wrapped row's piece, or the line scrolled sideways and cut with
            // the ellipsis at a side it runs past.
            let left = if wrapping { piece.from } else { state.left };
            let cut_start = !wrapping && state.left > 0;
            let cut_end = !wrapping && wide > state.left + text_room;
            let from = left + if cut_start { ell_in } else { 0 };
            let to = if wrapping {
                piece.to.min(left + text_room)
            } else {
                (state.left + text_room).saturating_sub(if cut_end { ell_in } else { 0 })
            };
            let quiet = look.color("muted-foreground");
            if cut_start {
                buf.set_string(text_x - 1, y, ell, Style::new().bg(t(lg)).fg(t(quiet)));
            }
            if cut_end {
                buf.set_string(
                    text_x + (to - state.left) as u16,
                    y,
                    ell,
                    Style::new().bg(t(lg)).fg(t(quiet)),
                );
            }
            drawn_rows.push(DrawnRow {
                segs: segs.clone(),
                left,
                to: if wrapping { piece.to } else { usize::MAX },
                first,
            });
            let mut col = 0usize;
            for (si, &(sl, a0, b0)) in segs.iter().enumerate() {
                let line = &state.lines[sl];
                let ranges: Vec<&Mark> = marks.iter().filter(|m| m.line == sl + 1 && m.range.is_some()).collect();
                // The matches on this line, a match across lines in its part of each.
                let found_here: Vec<(usize, usize, (Spot, Spot))> = matches
                    .iter()
                    .filter(|m| m.0.0 <= sl && sl <= m.1.0)
                    .map(|&m| {
                        let a = if m.0.0 == sl { m.0.1 } else { 0 };
                        let b = if m.1.0 == sl { m.1.1 } else { line.len() };
                        (a, b, m)
                    })
                    .collect();
                let links: Vec<(usize, usize)> = if underline_links && !fenced[sl] {
                    markdown::links(line, sl).iter().map(|k| (k.from, k.to)).collect()
                } else {
                    Vec::new()
                };
                let tokens = &lexed[sl];
                let line_depths = depths.get(sl).map_or(&[][..], Vec::as_slice);
                // The line's own column, which the marks count in.
                let mut own = text::width(&line[..a0]);
                let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
                for &(a, b, kind) in tokens {
                    if b <= a0 || a >= b0 {
                        continue;
                    }
                    let ink = kind
                        .piece()
                        .and_then(|p| look.paint(&format!("code-editor.base.rest.{p}"), "ink"))
                        .unwrap_or(text_ink);
                    let st = TextRole::Body.style(look).bg(t(lg)).fg(t(ink));
                    let st = if kind == Token::Comment {
                        st.add_modifier(Modifier::ITALIC)
                    } else {
                        st
                    };
                    for (o, ch) in line[a..b].char_indices() {
                        let byte = a + o;
                        if byte < a0 || byte >= b0 {
                            continue;
                        }
                        let w = text::char_width(ch);
                        let at = col;
                        let line_at = own;
                        col += w;
                        own += w;
                        if at < from || at + w > to {
                            continue;
                        }
                        let mut cs = st;
                        // A bracket in its depth's color, over the syntax's (drawn innermost).
                        if let Ok(d) = line_depths.binary_search_by_key(&byte, |x| x.0) {
                            cs = cs.fg(t(bracket_inks[line_depths[d].1]));
                        }
                        if let Some(m) = ranges.iter().find(|m| {
                            let (f, to) = m.range.unwrap_or((0, 0));
                            line_at + 1 >= f && line_at + 1 < to.max(f + 1)
                        }) {
                            let mk = look
                                .paint(&format!("code-editor.base.{}.rangeMark", m.tone.key()), "mark")
                                .unwrap_or(ink);
                            cs = cs.add_modifier(Modifier::UNDERLINED).underline_color(t(mk));
                        }
                        if links.iter().any(|&(f, e)| byte >= f && byte < e) {
                            cs = cs.add_modifier(Modifier::UNDERLINED).underline_color(t(ink));
                        }
                        let sel = selected((sl, byte));
                        let hit = found_here.iter().find(|&&(fa, fb, _)| byte >= fa && byte < fb);
                        let current = hit.is_some_and(|&(_, _, m)| span == Some(m));
                        if current {
                            cs = lit(cs, current_ground.unwrap_or(selection), lg);
                        } else if sel {
                            cs = lit(cs, selection, lg);
                        } else if hit.is_some()
                            && !underline_found
                            && let Some(g) = match_ground
                        {
                            cs = cs.bg(t(g));
                        }
                        if hit.is_some() && underline_found {
                            cs = cs.add_modifier(Modifier::UNDERLINED).underline_color(found);
                        }
                        if pair.is_some_and(|(p, q)| p == (sl, byte) || q == (sl, byte)) {
                            cs = lit(cs, paired, lg)
                                .add_modifier(Modifier::UNDERLINED)
                                .underline_color(t(pair_ring));
                        }
                        let x = text_x + (at - left) as u16;
                        let mut b4 = [0u8; 4];
                        // An indent guide at each step of the leading spaces, over the space.
                        let guided = guides
                            && ch == ' '
                            && line_at.is_multiple_of(INDENT_UNIT)
                            && sl == k
                            && a0 == 0
                            && byte < lead
                            && lead >= INDENT_UNIT
                            && lead < line.len();
                        let symbol = if guided { guide } else { ch.encode_utf8(&mut b4) };
                        let cs = if guided { cs.fg(t(guide_ink)) } else { cs };
                        buf[(x, y)].set_symbol(symbol).set_style(cs);
                    }
                }
                // A folded block's placeholder: the ellipsis on its muted ground.
                if si + 1 < segs.len() {
                    let at = col;
                    col += ph;
                    if at >= from && at + ph <= to {
                        let mut st = Style::new().bg(t(placeholder_ground)).fg(t(placeholder_ink));
                        if bare {
                            st = st.add_modifier(Modifier::REVERSED);
                        }
                        buf.set_string(text_x + (at - left) as u16, y, ell, st);
                    }
                }
            }
            // A selected line break: the cell after the line's last character, on its last row.
            let end = state.lines[kl].len();
            let room_end = if wrapping { left + text_room } else { to };
            if piece.last() && span.is_some_and(|(a, b)| a <= (kl, end) && b.0 > kl) && col >= from && col < room_end {
                let x = text_x + (col - left) as u16;
                buf[(x, y)].set_symbol(" ").set_style(lit(Style::new(), selection, lg));
            }
        }
        state.drawn = Drawn {
            area,
            text: Rect::new(text_x, text_y, text_room as u16, drawn_rows.len() as u16),
            rows: drawn_rows,
            fold_x: (fold_w > 0).then_some(inner_x + lint + gutter),
            bar: if bar > 0 {
                self.bar_layout(inner_w)
                    .into_iter()
                    .filter(|p| p.1 < bar)
                    .map(|(stop, row, x, w)| (stop, Rect::new(inner_x + x, area.y + row, w, 1)))
                    .collect()
            } else {
                Vec::new()
            },
        };
        if bar > 0 {
            let at = self.draw_bar(Rect::new(inner_x, area.y, inner_w, bar), buf, state);
            if rule > 0 {
                let rk = look
                    .paint("code-editor.base.rest.searchPanel", "rule")
                    .unwrap_or_else(|| look.color("border"));
                let y = area.y + bar;
                buf.set_style(Rect::new(inner_x, y, inner_w, 1), Style::new().bg(t(ground)));
                for x in inner_x..inner_x + inner_w {
                    buf[(x, y)].set_symbol(glyphs.rule).set_fg(t(rk));
                }
            }
            if focus {
                state.cursor_at = at;
            }
        }
        let left = if wrapping {
            pieces.get(caret_piece).map_or(0, |p| p.from)
        } else {
            state.left
        };
        // The caret's cell, where it is in view (a place shown in its stead may leave it out).
        if text_focus
            && caret_piece >= top
            && caret_piece < top + rows
            && caret_col >= left
            && caret_col - left <= text_room
        {
            state.cursor_at = Some(Position::new(
                text_x + (caret_col - left) as u16,
                text_y + (caret_piece - top) as u16,
            ));
        }
    }
}
