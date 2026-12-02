//! CodeEditor, from sokkel-design `parts/code-editor`.
//!
//! A document in a language, colored by its tokens in the `code-*` colors, with line numbers, the
//! caret's line shaded, undo and Tab indenting. Marks wash a line or underline a range in a tone,
//! with a dot in the lint gutter and their message said in the status line while the caret is on
//! their line ([`CodeEditor::tip`]). Boxed like a field, filling a pane, or one line at a control's
//! height as a query bar.
//!
//! The spec has no `cells` note; sokkel-tui's reading (proposal c12). Every line is a row; the
//! field variant draws the input edge at each row's ends as a text area does, the pane none, the
//! line variant is one row with no gutter. The gutter is the numbers right aligned with a column
//! each side (12 and 8 px), at least five columns (40 px), on the gutter's flat ground; the caret's
//! number in its focused ink. The lint gutter, while a mark carries a message, is two columns
//! (16 px) with the status dot in the mark's tone. The text is padded a column each side and
//! scrolls both ways to keep the caret in view; a line cut at a side shows the `ellipsis` there, in
//! `muted-foreground`, from the padding inward. A range mark is underlined in its tone; a line mark
//! washes the line. Built in: JSON, YAML, SQL and shell, colored by a small scanner (strings,
//! numbers, constants, keywords, comments, keys, punctuation, operators); any other language draws
//! in the text's ink. Not yet: the selection, brackets matched, the schema checks, completion,
//! hover, find and replace, folding, wiki links.
//!
//! Keys: the editing keys, Enter keeping the line's indent, Tab and Shift+Tab indenting and
//! outdenting the line by two spaces, Ctrl+Z and Ctrl+Y undoing and redoing, Ctrl+Enter running
//! (`onRun`; Enter too in the line variant). Escape then Tab leaves the editor, as the status line
//! says while an editable editor has focus (`words.leave`). In the line variant Tab and Shift+Tab
//! move focus as from a field and no leave hint is said (contract 0.38.9).

use crate::keys::{Key, KeyPress};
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

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorEvent {
    /// Not the editor's: Tab after Escape, say, which leaves it.
    Ignored,
    Moved,
    /// The document changed (`onChange`): [`EditorState::text`].
    Edited,
    /// Ctrl+Enter, or Enter in the line variant (`onRun`).
    Run,
    /// Escape: the next Tab leaves the editor.
    Escaped,
}

/// The document, the caret, the scroll and the history: what lives between frames.
#[derive(Debug, Clone)]
pub struct EditorState {
    lines: Vec<String>,
    /// The caret: a line and a byte offset on it.
    line: usize,
    col: usize,
    top: usize,
    left: usize,
    undo: Vec<(Vec<String>, usize, usize)>,
    redo: Vec<(Vec<String>, usize, usize)>,
    pub focused: bool,
    escaped: bool,
    cursor_at: Option<Position>,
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
            top: 0,
            left: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            focused: false,
            escaped: false,
            cursor_at: None,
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

    /// Replace the document without a step in the history (a new `value`).
    pub fn set_text(&mut self, text: &str) {
        let caret = (self.line, self.col);
        *self = EditorState {
            focused: self.focused,
            ..EditorState::new(text)
        };
        self.line = caret.0.min(self.lines.len() - 1);
        self.col = caret.1.min(self.lines[self.line].len());
        while !self.lines[self.line].is_char_boundary(self.col) {
            self.col -= 1;
        }
    }

    /// The caret: its line and its column, both from 1.
    pub fn caret(&self) -> (usize, usize) {
        (self.line + 1, text::width(&self.lines[self.line][..self.col]) + 1)
    }

    /// Put the caret on a line and a column, both from 1.
    pub fn set_caret(&mut self, line: usize, col: usize) {
        self.line = line.saturating_sub(1).min(self.lines.len() - 1);
        self.col = Self::to_col(&self.lines[self.line], col.saturating_sub(1));
    }

    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor_at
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

    fn keep(&mut self) {
        self.undo.push((self.lines.clone(), self.line, self.col));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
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

/// The editor's own words (`CODE_EDITOR_WORDS`), with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeEditorWords {
    /// How to leave an editor whose Tab indents (`codeEditor.leave`).
    pub leave: String,
}

impl Default for CodeEditorWords {
    fn default() -> CodeEditorWords {
        CodeEditorWords {
            leave: "Tab indents. Press Escape, then Tab, to move on.".into(),
        }
    }
}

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
    words: CodeEditorWords,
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
            words: CodeEditorWords::default(),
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

    pub fn words(mut self, words: CodeEditorWords) -> Self {
        self.words = words;
        self
    }

    /// What the status line says: the messages of the marks on the caret's line; else, while the
    /// editor is editable and its Tab indents, how to leave it (`words.leave`, which sokkel-ui reads
    /// to a screen reader on the editable text).
    pub fn tip(&self, state: &EditorState) -> Option<String> {
        let line = state.line + 1;
        let said: Vec<&str> = self
            .marks
            .iter()
            .filter(|m| m.line == line)
            .filter_map(|m| m.message.as_deref())
            .collect();
        if !said.is_empty() {
            return Some(said.join(" "));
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

    fn lint_width(&self) -> u16 {
        if self.variant != EditorVariant::Line && self.marks.iter().any(|m| m.message.is_some()) {
            crate::cells::cols(16.0)
        } else {
            0
        }
    }

    /// Answer a key while the editor has focus.
    pub fn handle(&self, state: &mut EditorState, key: KeyPress) -> EditorEvent {
        if key.alt {
            return EditorEvent::Ignored;
        }
        let escaped = std::mem::take(&mut state.escaped);
        if key.ctrl {
            return match key.key {
                Key::Enter if self.runs => EditorEvent::Run,
                Key::Char('z') if !self.read_only => match state.undo.pop() {
                    Some((lines, l, c)) => {
                        state
                            .redo
                            .push((std::mem::replace(&mut state.lines, lines), state.line, state.col));
                        state.line = l;
                        state.col = c;
                        EditorEvent::Edited
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Char('y') | Key::Char('Z') if !self.read_only => match state.redo.pop() {
                    Some((lines, l, c)) => {
                        state
                            .undo
                            .push((std::mem::replace(&mut state.lines, lines), state.line, state.col));
                        state.line = l;
                        state.col = c;
                        EditorEvent::Edited
                    }
                    None => EditorEvent::Ignored,
                },
                Key::Home => {
                    state.line = 0;
                    state.col = 0;
                    EditorEvent::Moved
                }
                Key::End => {
                    state.line = state.lines.len() - 1;
                    state.col = state.here().len();
                    EditorEvent::Moved
                }
                _ => EditorEvent::Ignored,
            };
        }
        let edit = !self.read_only;
        match key.key {
            Key::Escape => {
                state.escaped = true;
                EditorEvent::Escaped
            }
            Key::Tab | Key::BackTab if escaped || self.read_only || self.variant == EditorVariant::Line => {
                EditorEvent::Ignored
            }
            Key::Left if state.col > 0 => {
                state.col = state.prev();
                EditorEvent::Moved
            }
            Key::Left if state.line > 0 => {
                state.line -= 1;
                state.col = state.here().len();
                EditorEvent::Moved
            }
            Key::Right if state.col < state.here().len() => {
                state.col = state.next();
                EditorEvent::Moved
            }
            Key::Right if state.line + 1 < state.lines.len() => {
                state.line += 1;
                state.col = 0;
                EditorEvent::Moved
            }
            Key::Up if state.line > 0 => {
                state.vertical(state.line - 1);
                EditorEvent::Moved
            }
            Key::Down if state.line + 1 < state.lines.len() => {
                state.vertical(state.line + 1);
                EditorEvent::Moved
            }
            Key::PageUp => {
                state.vertical(state.line.saturating_sub(10));
                EditorEvent::Moved
            }
            Key::PageDown => {
                state.vertical(state.line + 10);
                EditorEvent::Moved
            }
            Key::Home => {
                // To the indent's end, then the line's start.
                let indent = state.here().len() - state.here().trim_start().len();
                state.col = if state.col == indent { 0 } else { indent };
                EditorEvent::Moved
            }
            Key::End => {
                state.col = state.here().len();
                EditorEvent::Moved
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
                let indent: String = state.here().chars().take_while(|c| *c == ' ').collect();
                let rest = state.lines[state.line].split_off(state.col);
                state.line += 1;
                state.lines.insert(state.line, format!("{indent}{rest}"));
                state.col = indent.len();
                EditorEvent::Edited
            }
            Key::Tab => {
                state.keep();
                let l = state.line;
                state.lines[l].insert_str(0, "  ");
                state.col += 2;
                EditorEvent::Edited
            }
            Key::BackTab => {
                let l = state.line;
                let n = state.lines[l].len() - state.lines[l].trim_start_matches(' ').len();
                let take = n.min(2);
                if take == 0 {
                    return EditorEvent::Ignored;
                }
                state.keep();
                state.lines[l].replace_range(..take, "");
                state.col = state.col.saturating_sub(take);
                EditorEvent::Edited
            }
            Key::Char(c) if !c.is_control() => {
                state.keep();
                let (l, col) = (state.line, state.col);
                state.lines[l].insert(col, c);
                state.col += c.len_utf8();
                EditorEvent::Edited
            }
            Key::Backspace if state.col > 0 => {
                state.keep();
                let from = state.prev();
                let (l, col) = (state.line, state.col);
                state.lines[l].replace_range(from..col, "");
                state.col = from;
                EditorEvent::Edited
            }
            Key::Backspace if state.line > 0 => {
                state.keep();
                let here = state.lines.remove(state.line);
                state.line -= 1;
                state.col = state.here().len();
                let l = state.line;
                state.lines[l].push_str(&here);
                EditorEvent::Edited
            }
            Key::Delete if state.col < state.here().len() => {
                state.keep();
                let to = state.next();
                let (l, col) = (state.line, state.col);
                state.lines[l].replace_range(col..to, "");
                EditorEvent::Edited
            }
            Key::Delete if state.line + 1 < state.lines.len() => {
                state.keep();
                let next = state.lines.remove(state.line + 1);
                let l = state.line;
                state.lines[l].push_str(&next);
                EditorEvent::Edited
            }
            _ => EditorEvent::Ignored,
        }
    }

    /// Text pasted at the caret; in the line variant a line break becomes a space.
    pub fn paste(&self, state: &mut EditorState, text: &str) -> EditorEvent {
        if self.read_only || text.is_empty() {
            return EditorEvent::Ignored;
        }
        let mut text = text.replace("\r\n", "\n");
        if self.variant == EditorVariant::Line {
            text = text.replace('\n', " ");
        }
        let text: String = text.chars().filter(|&c| c == '\n' || !c.is_control()).collect();
        state.keep();
        let rest = state.lines[state.line].split_off(state.col);
        let mut parts = text.split('\n');
        let first = parts.next().unwrap_or("");
        let l = state.line;
        state.lines[l].push_str(first);
        state.col = state.lines[l].len();
        for p in parts {
            state.line += 1;
            state.lines.insert(state.line, p.to_string());
            state.col = p.len();
        }
        let l = state.line;
        state.lines[l].push_str(&rest);
        EditorEvent::Edited
    }
}

impl StatefulWidget for &CodeEditor<'_> {
    type State = EditorState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut EditorState) {
        let area = area.intersection(buf.area);
        state.cursor_at = None;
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
        let lint = self.lint_width();
        let gutter = self.gutter_width(state);
        let text_x = inner_x + lint + gutter + 1;
        let text_room = (inner_x + inner_w).saturating_sub(text_x + 1) as usize;
        let rows = area.height as usize;

        // Keep the caret in view.
        if state.line < state.top {
            state.top = state.line;
        } else if state.line >= state.top + rows {
            state.top = state.line + 1 - rows;
        }
        // A line cut at either side shows the ellipsis there, from its padding column inward; the
        // caret keeps clear of it (ASCII's is three columns).
        let ell = glyphs.ellipsis;
        let ell_in = text::width(ell).saturating_sub(1);
        let caret_col = text::width(&state.lines[state.line][..state.col]);
        if caret_col < state.left + if state.left > 0 { ell_in } else { 0 } {
            state.left = caret_col.saturating_sub(ell_in);
        } else if text_room > ell_in && caret_col >= state.left + text_room - ell_in {
            state.left = caret_col + 1 - (text_room - ell_in);
        }

        let gk = |s: &str| format!("code-editor.base.{s}.gutter");
        let gutter_ground = look.paint(&gk("rest"), "ground").unwrap_or(ground);
        let gutter_ink = look
            .paint(&gk("rest"), "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let gutter_lit = look.paint(&gk("focus"), "ink").unwrap_or(gutter_ink);
        let shaded = match self.active_line {
            ActiveLine::Off => false,
            ActiveLine::On => focus,
            ActiveLine::Always => true,
        } && self.variant != EditorVariant::Line;
        let active = look
            .paint(
                if focus {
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

        for r in 0..rows {
            let k = state.top + r;
            let y = area.y + r as u16;
            if k >= state.lines.len() {
                break;
            }
            let line_mark = self
                .marks
                .iter()
                .filter(|m| m.line == k + 1 && m.range.is_none())
                .map(|m| m.tone)
                .max();
            let mut lg = ground;
            if shaded && k == state.line {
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
                if let Some(tone) = self
                    .marks
                    .iter()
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
                let n = (k + 1).to_string();
                let lit = k == state.line && (shaded || focus);
                let ink = if lit { gutter_lit } else { gutter_ink };
                buf.set_string(
                    g.right() - 1 - n.len() as u16,
                    y,
                    &n,
                    Style::new().bg(t(gutter_ground)).fg(t(ink)),
                );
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
            let line = &state.lines[k];
            let ranges: Vec<&Mark> = self
                .marks
                .iter()
                .filter(|m| m.line == k + 1 && m.range.is_some())
                .collect();
            let cut_start = state.left > 0;
            let cut_end = text::width(line) > state.left + text_room;
            let from = state.left + if cut_start { ell_in } else { 0 };
            let to = (state.left + text_room).saturating_sub(if cut_end { ell_in } else { 0 });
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
            let mut col = 0usize;
            for (a, b, kind) in scan(self.language, line) {
                let ink = kind
                    .piece()
                    .and_then(|p| look.paint(&format!("code-editor.base.rest.{p}"), "ink"))
                    .unwrap_or(text_ink);
                let mut st = TextRole::Body.style(look).bg(t(lg)).fg(t(ink));
                if kind == Token::Comment {
                    st = st.add_modifier(Modifier::ITALIC);
                }
                for ch in line[a..b].chars() {
                    let w = text::char_width(ch);
                    let at = col;
                    col += w;
                    if at < from || at + w > to {
                        continue;
                    }
                    let mut cs = st;
                    if let Some(m) = ranges.iter().find(|m| {
                        let (f, to) = m.range.unwrap_or((0, 0));
                        at + 1 >= f && at + 1 < to.max(f + 1)
                    }) {
                        let mk = look
                            .paint(&format!("code-editor.base.{}.rangeMark", m.tone.key()), "mark")
                            .unwrap_or(ink);
                        cs = cs.add_modifier(Modifier::UNDERLINED).underline_color(t(mk));
                        if bare {
                            cs = cs.add_modifier(Modifier::UNDERLINED);
                        }
                    }
                    let x = text_x + (at - state.left) as u16;
                    let mut b4 = [0u8; 4];
                    buf[(x, y)].set_symbol(ch.encode_utf8(&mut b4)).set_style(cs);
                }
            }
        }
        if focus {
            let r = state.line - state.top;
            if r < rows {
                state.cursor_at = Some(Position::new(
                    text_x + (caret_col - state.left) as u16,
                    area.y + r as u16,
                ));
            }
        }
    }
}
