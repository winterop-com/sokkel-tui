//! The markdown tree (sokkel-design `markdown/README.md`): a markdown text read once into a tree,
//! which [`crate::MarkdownView`] draws. A tree read elsewhere (a server's, as the contract's
//! mdast JSON) is read with [`MarkdownTree::from_mdast`] and drawn the same.
//!
//! The tree holds what the text says, never what an app allows: whether a link is live, which
//! schemes are allowed and whether raw HTML is read are the view's options. It holds CommonMark and
//! GitHub-flavored markdown (tables, task items, strikethrough, footnotes, autolinks), math, and
//! what a vault writes: the frontmatter, callouts with their titles and folds, links between notes
//! and embeds, tags, highlights and the app's part markers. HTML comments and `%%` comments are
//! never read into it.
//!
//! The text is read with pulldown-cmark, then the vault's nodes are read from it as the contract
//! says. Where this reader is narrower than sokkel-ui's `parseMarkdown` (proposal c13): a highlight
//! is read inside one run of text, not across emphasis; a `%%` comment is dropped outside fences
//! only; a frontmatter block is read when its lines look like properties, without reading the YAML.

use pulldown_cmark::{CodeBlockKind, Event, LinkType, Options, Parser, Tag, TagEnd};
use serde_json::Value;

/// A callout's kind, the five it draws as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl CalloutKind {
    /// The kind a marker draws as (the contract's list), `None` for a marker that leaves a quote.
    pub fn of(marker: &str) -> Option<CalloutKind> {
        Some(match marker {
            "note" | "info" | "todo" | "abstract" | "summary" | "tldr" | "example" | "quote" | "cite" => {
                CalloutKind::Note
            }
            "tip" | "hint" | "success" | "check" | "done" => CalloutKind::Tip,
            "important" | "question" | "help" | "faq" => CalloutKind::Important,
            "warning" | "attention" => CalloutKind::Warning,
            "caution" | "danger" | "error" | "failure" | "fail" | "missing" | "bug" => CalloutKind::Caution,
            _ => return None,
        })
    }

    /// Its name in the paints (`markdown-view.<kind>.rest.container`).
    pub fn key(self) -> &'static str {
        match self {
            CalloutKind::Note => "note",
            CalloutKind::Tip => "tip",
            CalloutKind::Important => "important",
            CalloutKind::Warning => "warning",
            CalloutKind::Caution => "caution",
        }
    }

    fn is_five(marker: &str) -> bool {
        matches!(marker, "note" | "tip" | "important" | "warning" | "caution")
    }
}

/// What an embed holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EmbedKind {
    /// A note the app draws.
    Note,
    /// An image file, with its width and height where given.
    Image {
        alt: String,
        width: Option<u32>,
        height: Option<u32>,
    },
    /// Any other file: a link to it.
    File,
}

/// A run of text and what is inside it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Inline {
    Text(String),
    /// A single line break: a space.
    SoftBreak,
    /// A hard line break.
    Break,
    Emphasis(Vec<Inline>),
    Strong(Vec<Inline>),
    Delete(Vec<Inline>),
    Code(String),
    Math(String),
    Link {
        url: String,
        children: Vec<Inline>,
    },
    Image {
        url: String,
        alt: String,
    },
    WikiLink {
        target: String,
        heading: Option<String>,
        label: Option<String>,
    },
    Embed {
        kind: EmbedKind,
        target: String,
        heading: Option<String>,
    },
    Tag(String),
    Highlight(Vec<Inline>),
    FootnoteRef(String),
    /// Raw HTML, as typed.
    Html(String),
    /// The app's own part, by its ID.
    Part(String),
}

/// One item of a list: a task item's box, and its blocks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ListItem {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

/// A block of the text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Block {
    /// The YAML frontmatter, first in the root.
    Frontmatter(String),
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    /// A list: its first number where it is numbered.
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Quote(Vec<Block>),
    Callout {
        kind: CalloutKind,
        marker: String,
        /// The title written after the marker, else a further marker's own word capitalized;
        /// `None` for one of the five with nothing written, which says its kind's word.
        title: Option<Vec<Inline>>,
        /// `Some(false)` folds it closed (`-`), `Some(true)` open (`+`): either makes the title a
        /// fold.
        fold: Option<bool>,
        blocks: Vec<Block>,
    },
    Code {
        lang: Option<String>,
        code: String,
    },
    Math(String),
    Rule,
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Html(String),
    /// A note embedded alone on its line.
    Embed {
        target: String,
        heading: Option<String>,
    },
    Part(String),
}

/// A footnote's definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Footnote {
    pub label: String,
    pub blocks: Vec<Block>,
}

/// Where a block was written in its source (mdast's `position`, 1-based lines).
///
/// `path` finds the block in the tree: its place among the root's blocks, then among a quote's or
/// a callout's blocks; a list's place is followed by an item's, which is a node of its own, then
/// by a block's place among the item's blocks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockLines {
    pub path: Vec<u16>,
    pub start: u32,
    pub end: u32,
}

/// A text read into its tree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct MarkdownTree {
    pub blocks: Vec<Block>,
    pub footnotes: Vec<Footnote>,
    /// The lines each block was written across, where the tree knows them (a text read here; a
    /// tree read elsewhere with its nodes' `position`). Footnotes' blocks are not listed.
    pub positions: Vec<BlockLines>,
}

/// Image file endings (the contract's list).
const IMAGE_ENDINGS: [&str; 9] = ["apng", "avif", "bmp", "gif", "jpg", "jpeg", "png", "svg", "webp"];

impl MarkdownTree {
    /// Read `text` into its tree, its part markers `<!-- part:ID -->`.
    pub fn parse(text: &str) -> MarkdownTree {
        MarkdownTree::parse_with(text, "part")
    }

    /// Read `text` into its tree, its part markers starting with `marker`.
    pub fn parse_with(text: &str, marker: &str) -> MarkdownTree {
        let text = text.replace("\r\n", "\n");
        let (front, body) = split_frontmatter(&text);
        let before = text[..text.len() - body.len()].matches('\n').count() as u32;
        let (body, marks) = drop_percent_comments(body);
        let mut opts = Options::empty();
        opts.insert(Options::ENABLE_TABLES);
        opts.insert(Options::ENABLE_FOOTNOTES);
        opts.insert(Options::ENABLE_STRIKETHROUGH);
        opts.insert(Options::ENABLE_TASKLISTS);
        opts.insert(Options::ENABLE_MATH);
        opts.insert(Options::ENABLE_WIKILINKS);
        let line_of = |at: usize| -> u32 {
            let k = marks.partition_point(|&(o, _)| o <= at).saturating_sub(1);
            marks.get(k).map_or(0, |m| m.1) + before + 1
        };
        let mut b = Builder::new(marker);
        for (ev, range) in Parser::new_ext(&body, opts).into_offset_iter() {
            // The last line written on, blank lines after it left out.
            let written = body.get(range.clone()).map_or(0, |w| w.trim_end().len());
            let lines = (line_of(range.start), line_of(range.start + written.saturating_sub(1)));
            b.event(ev, lines);
        }
        let mut tree = b.finish();
        if let Some(f) = front {
            tree.blocks.insert(0, Block::Frontmatter(f.to_string()));
            for p in &mut tree.positions {
                p.path[0] += 1;
            }
            tree.positions.insert(
                0,
                BlockLines {
                    path: vec![0],
                    start: 1,
                    end: before.max(1),
                },
            );
        }
        tree
    }

    /// The headings, in order: each one's level, words, and the id its words make (lowercased,
    /// spaces as dashes, punctuation dropped; a repeated one numbered `-1`, `-2` after the first).
    pub fn headings(&self) -> Vec<(u8, String, String)> {
        let mut out = Vec::new();
        let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for b in &self.blocks {
            if let Block::Heading { level, inlines } = b {
                let words = plain(inlines);
                let base = slug(&words);
                let n = seen.entry(base.clone()).or_insert(0);
                let id = if *n == 0 { base.clone() } else { format!("{base}-{n}") };
                *n += 1;
                out.push((*level, words, id));
            }
        }
        out
    }

    /// The block a `line` of the source opens at (1-based): the innermost one written across it,
    /// else the first written after it. None where the tree knows no lines.
    pub fn block_at(&self, line: u32) -> Option<&BlockLines> {
        self.positions
            .iter()
            .filter(|p| p.start <= line && line <= p.end)
            .max_by_key(|p| p.path.len())
            .or_else(|| {
                self.positions
                    .iter()
                    .filter(|p| p.start > line)
                    .min_by_key(|p| (p.start, std::cmp::Reverse(p.path.len())))
            })
    }

    /// The frontmatter's YAML, where the text has one.
    pub fn frontmatter(&self) -> Option<&str> {
        match self.blocks.first() {
            Some(Block::Frontmatter(f)) => Some(f),
            _ => None,
        }
    }

    /// A tree read elsewhere, as the contract's mdast JSON (`schema/markdown-tree.schema.json`):
    /// the root's children read into blocks. A node of a type it does not know is read as its text.
    pub fn from_mdast(root: &Value) -> MarkdownTree {
        let mut footnotes = Vec::new();
        let mut blocks = Vec::new();
        let mut positions = Vec::new();
        let defs = definitions(root);
        for n in children(root) {
            if n["type"] == "footnoteDefinition" {
                footnotes.push(Footnote {
                    label: str_of(n, "identifier"),
                    blocks: mdast_blocks(n, &defs),
                });
            } else if let Some(b) = mdast_block(n, &defs) {
                mdast_positions(n, vec![blocks.len() as u16], &defs, &mut positions);
                blocks.push(b);
            }
        }
        MarkdownTree {
            blocks,
            footnotes,
            positions,
        }
    }
}

/// The words of a run of inlines, as plain text: the data's words (a heading's id, a link's label),
/// a link between notes with glyphs.json's Unicode `chevron-right`. What a part draws goes through
/// [`plain_in`] with its glyph set's chevron.
pub fn plain(inlines: &[Inline]) -> String {
    plain_in(inlines, crate::Charset::Unicode.glyphs().chevron)
}

/// The words of a run of inlines, as plain text, a link between notes with `chevron` between its
/// note and its heading.
pub fn plain_in(inlines: &[Inline], chevron: &str) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Text(t) | Inline::Code(t) | Inline::Math(t) | Inline::Html(t) => s += t,
            Inline::SoftBreak | Inline::Break => s.push(' '),
            Inline::Emphasis(c) | Inline::Strong(c) | Inline::Delete(c) | Inline::Highlight(c) => {
                s += &plain_in(c, chevron)
            }
            Inline::Link { children, .. } => s += &plain_in(children, chevron),
            Inline::Image { alt, .. } => s += alt,
            Inline::WikiLink { target, heading, label } => {
                s += &wiki_words(target, heading.as_deref(), label.as_deref(), chevron)
            }
            Inline::Embed { target, .. } => s += target,
            Inline::Tag(t) => {
                s.push('#');
                s += t;
            }
            Inline::FootnoteRef(_) | Inline::Part(_) => {}
        }
    }
    s
}

/// The words a link between notes shows: its label, else its target with `chevron` (the glyph set's
/// `chevron-right`: `›`, ASCII `>`) and the heading.
pub fn wiki_words(target: &str, heading: Option<&str>, label: Option<&str>, chevron: &str) -> String {
    if let Some(l) = label {
        return l.to_string();
    }
    match heading {
        Some(h) => format!("{target} {chevron} {h}"),
        None => target.to_string(),
    }
}

/// A heading's id from its words.
pub fn slug(words: &str) -> String {
    words
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// The frontmatter and the text after it: `---` on the first line, closed by `---` or `...` on a
/// line of its own, every line between reading as properties.
fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let Some(rest) = text.strip_prefix("---\n") else {
        return (None, text);
    };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        let l = line.trim_end_matches('\n');
        if l == "---" || l == "..." {
            let value = rest[..at].trim_end_matches('\n');
            let after = &rest[at + line.len()..];
            return if value.lines().all(reads_as_property) {
                (Some(value), after)
            } else {
                (None, text)
            };
        }
        at += line.len();
    }
    (None, text)
}

/// A line of a frontmatter block: blank, a comment, indented, a list item, or a key and a colon.
fn reads_as_property(l: &str) -> bool {
    let t = l.trim_start();
    if t.is_empty() || t.starts_with('#') || l.starts_with(' ') || l.starts_with('\t') || t.starts_with("- ") {
        return true;
    }
    match l.split_once(':') {
        Some((k, _)) => !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || "_- ".contains(c)),
        None => false,
    }
}

/// The text with `%%` comments dropped, outside fenced code: from a `%%` to the next, over any
/// number of lines; one written escaped (`\%%`) or left open stays words.
/// Also where the kept text's source lines start (a byte of it, and the line counted from 0), so a
/// block's position names the lines it was written across.
fn drop_percent_comments(text: &str) -> (String, Vec<(usize, u32)>) {
    let mut out = Kept::default();
    let mut prose = String::new();
    let mut fence: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        match &fence {
            Some(f) => {
                out.keep(line);
                if t.starts_with(f.as_str()) {
                    fence = None;
                }
            }
            None if t.starts_with("```") || t.starts_with("~~~") => {
                strip_comments(&prose, &mut out);
                prose.clear();
                fence = Some(t[..3].to_string());
                out.keep(line);
            }
            None => prose += line,
        }
    }
    strip_comments(&prose, &mut out);
    (out.text, out.marks)
}

/// The text kept, where its source lines start, and the source line it has reached.
#[derive(Default)]
struct Kept {
    text: String,
    marks: Vec<(usize, u32)>,
    at: u32,
}

impl Kept {
    fn keep(&mut self, s: &str) {
        self.marks.push((self.text.len(), self.at));
        for ch in s.chars() {
            self.text.push(ch);
            if ch == '\n' {
                self.at += 1;
                self.marks.push((self.text.len(), self.at));
            }
        }
    }

    fn skip(&mut self, s: &str) {
        self.at += s.matches('\n').count() as u32;
    }
}

fn strip_comments(s: &str, out: &mut Kept) {
    let mut rest = s;
    loop {
        let open = rest
            .match_indices("%%")
            .map(|(k, _)| k)
            .find(|&k| !rest[..k].ends_with('\\'));
        match open.and_then(|k| rest[k + 2..].find("%%").map(|e| (k, k + 2 + e + 2))) {
            Some((k, end)) => {
                out.keep(&rest[..k]);
                out.skip(&rest[k..end]);
                rest = &rest[end..];
            }
            None => {
                out.keep(rest);
                return;
            }
        }
    }
}

/// What an open tag gathers while its events arrive.
#[derive(Debug)]
enum Open {
    Root,
    Paragraph,
    Heading(u8),
    Quote,
    List(Option<u64>),
    Item,
    Code(Option<String>),
    Html,
    Footnote(String),
    Table,
    TableHead,
    Row,
    Cell,
    Emphasis,
    Strong,
    Strike,
    Link(String, LinkType),
    Image(String, LinkType),
    Skip,
}

#[derive(Debug)]
struct Frame {
    open: Open,
    /// The source line it opened on.
    start: u32,
    blocks: Vec<Block>,
    inlines: Vec<Inline>,
    items: Vec<ListItem>,
    task: Option<bool>,
    cells: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    head: Vec<Vec<Inline>>,
    text: String,
}

impl Frame {
    fn new(open: Open) -> Frame {
        Frame {
            open,
            start: 0,
            blocks: Vec::new(),
            inlines: Vec::new(),
            items: Vec::new(),
            task: None,
            cells: Vec::new(),
            rows: Vec::new(),
            head: Vec::new(),
            text: String::new(),
        }
    }

    /// Inlines given to a block container (a tight list's item) make a paragraph.
    fn flush(&mut self) {
        if !self.inlines.is_empty() {
            let inl = std::mem::take(&mut self.inlines);
            self.blocks.push(paragraph(inl));
        }
    }
}

struct Builder {
    stack: Vec<Frame>,
    footnotes: Vec<Footnote>,
    marker: String,
    positions: Vec<BlockLines>,
    /// The lines of the block about to be pushed.
    lines: Option<(u32, u32)>,
}

impl Builder {
    fn new(marker: &str) -> Builder {
        Builder {
            stack: vec![Frame::new(Open::Root)],
            footnotes: Vec::new(),
            marker: marker.to_string(),
            positions: Vec::new(),
            lines: None,
        }
    }

    /// The path of the place a block pushed now takes: each open container's place in the one
    /// around it, then the place after the top's blocks. None inside a footnote.
    fn path_here(&self) -> Option<Vec<u16>> {
        let mut path = Vec::new();
        for w in self.stack.windows(2) {
            let (outer, inner) = (&w[0], &w[1]);
            match inner.open {
                Open::Footnote(_) => return None,
                Open::Quote | Open::List(_) => path.push(outer.blocks.len() as u16),
                Open::Item => path.push(outer.items.len() as u16),
                _ => {}
            }
        }
        path.push(self.stack.last()?.blocks.len() as u16);
        Some(path)
    }

    fn top(&mut self) -> &mut Frame {
        self.stack.last_mut().expect("the root frame")
    }

    fn push_block(&mut self, b: Block) {
        self.top().flush();
        if let (Some((start, end)), Some(path)) = (self.lines.take(), self.path_here()) {
            self.positions.push(BlockLines { path, start, end });
        }
        self.top().blocks.push(b);
    }

    fn push_inline(&mut self, i: Inline) {
        self.top().inlines.push(i);
    }

    /// `<!-- part:ID -->` as its ID; another comment as `Some(None)`, dropped; other HTML `None`.
    fn comment(&self, html: &str) -> Option<Option<String>> {
        let t = html.trim();
        let inner = t.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
        let id = inner
            .strip_prefix(&self.marker)
            .and_then(|r| r.strip_prefix(':'))
            .map(|id| id.trim().to_string())
            .filter(|id| !id.is_empty() && !id.contains(char::is_whitespace));
        Some(id)
    }

    fn event(&mut self, ev: Event, (start, end): (u32, u32)) {
        self.lines = None;
        match ev {
            Event::Start(tag) => {
                let open = match tag {
                    Tag::Paragraph => Open::Paragraph,
                    Tag::Heading { level, .. } => Open::Heading(level as u8),
                    Tag::BlockQuote(_) => Open::Quote,
                    Tag::CodeBlock(kind) => Open::Code(match kind {
                        CodeBlockKind::Fenced(l) => {
                            let l = l.split_whitespace().next().unwrap_or("").to_string();
                            (!l.is_empty()).then_some(l)
                        }
                        CodeBlockKind::Indented => None,
                    }),
                    Tag::HtmlBlock => Open::Html,
                    Tag::List(start) => Open::List(start),
                    Tag::Item => Open::Item,
                    Tag::FootnoteDefinition(l) => Open::Footnote(l.to_string()),
                    Tag::Table(_) => Open::Table,
                    Tag::TableHead => Open::TableHead,
                    Tag::TableRow => Open::Row,
                    Tag::TableCell => Open::Cell,
                    Tag::Emphasis => Open::Emphasis,
                    Tag::Strong => Open::Strong,
                    Tag::Strikethrough => Open::Strike,
                    Tag::Link {
                        link_type, dest_url, ..
                    } => Open::Link(dest_url.to_string(), link_type),
                    Tag::Image {
                        link_type, dest_url, ..
                    } => Open::Image(dest_url.to_string(), link_type),
                    _ => Open::Skip,
                };
                // A block opened inside a tight item takes the item's words before it.
                if matches!(
                    open,
                    Open::Paragraph
                        | Open::Heading(_)
                        | Open::Quote
                        | Open::Code(_)
                        | Open::List(_)
                        | Open::Html
                        | Open::Table
                ) {
                    self.top().flush();
                }
                let mut f = Frame::new(open);
                f.start = start;
                self.stack.push(f);
            }
            Event::End(tag) => self.end(tag, end),
            Event::Text(t) => {
                let top = self.top();
                match top.open {
                    Open::Code(_) | Open::Html => top.text += &t,
                    _ => top.inlines.push(Inline::Text(t.to_string())),
                }
            }
            Event::Code(t) => self.push_inline(Inline::Code(t.to_string())),
            Event::InlineMath(t) => self.push_inline(Inline::Math(t.to_string())),
            Event::DisplayMath(t) => {
                // Display math stands as a block where it is alone in its paragraph.
                self.push_inline(Inline::Math(format!("\u{0}{t}")));
            }
            Event::Html(h) => {
                let top = self.top();
                top.text += &h;
            }
            Event::InlineHtml(h) => match self.comment(&h) {
                Some(Some(id)) => self.push_inline(Inline::Part(id)),
                Some(None) => {}
                None => self.push_inline(Inline::Html(h.to_string())),
            },
            Event::FootnoteReference(l) => self.push_inline(Inline::FootnoteRef(l.to_string())),
            Event::SoftBreak => self.push_inline(Inline::SoftBreak),
            Event::HardBreak => self.push_inline(Inline::Break),
            Event::Rule => {
                self.lines = Some((start, end));
                self.push_block(Block::Rule)
            }
            Event::TaskListMarker(done) => self.top().task = Some(done),
        }
    }

    fn end(&mut self, _end: TagEnd, end: u32) {
        let Some(mut f) = self.stack.pop() else {
            return;
        };
        let end = end.max(f.start);
        self.lines = Some((f.start, end));
        if matches!(f.open, Open::Quote | Open::Item | Open::Footnote(_)) {
            f.flush();
        }
        let open = std::mem::replace(&mut f.open, Open::Skip);
        match open {
            Open::Root => {
                f.open = Open::Root;
                self.stack.push(f);
            }
            Open::Paragraph => {
                let b = paragraph(f.inlines);
                if !matches!(&b, Block::Paragraph(i) if i.is_empty()) {
                    self.push_block(b);
                }
            }
            Open::Heading(level) => self.push_block(Block::Heading {
                level,
                inlines: normalize(f.inlines),
            }),
            Open::Quote => {
                f.flush();
                let (n, lines) = (f.blocks.len(), self.lines);
                let b = quote(f.blocks);
                // A callout whose marker's paragraph held only its title drops that paragraph.
                if let (Block::Callout { blocks, .. }, Some(at)) = (&b, self.path_here())
                    && blocks.len() + 1 == n
                {
                    let d = at.len();
                    self.positions
                        .retain(|p| !(p.path.starts_with(&at) && p.path.get(d) == Some(&0)));
                    for p in &mut self.positions {
                        if p.path.len() > d && p.path.starts_with(&at) {
                            p.path[d] -= 1;
                        }
                    }
                }
                self.lines = lines;
                self.push_block(b);
            }
            Open::List(start) => self.push_block(Block::List { start, items: f.items }),
            Open::Item => {
                f.flush();
                let item = ListItem {
                    task: f.task,
                    blocks: f.blocks,
                };
                // The item's own place: its list's path, then its place among the items.
                if let (Some(mut path), Some((start, end))) = (self.path_here(), self.lines.take()) {
                    path.pop();
                    path.push(self.stack.last().map_or(0, |l| l.items.len()) as u16);
                    self.positions.push(BlockLines { path, start, end });
                }
                if let Some(Frame {
                    open: Open::List(_),
                    items,
                    ..
                }) = self.stack.last_mut()
                {
                    items.push(item);
                }
            }
            Open::Code(lang) => {
                let code = f.text.strip_suffix('\n').unwrap_or(&f.text).to_string();
                if lang.as_deref() == Some("math") {
                    self.push_block(Block::Math(code));
                } else {
                    self.push_block(Block::Code { lang, code });
                }
            }
            Open::Html => match self.comment(&f.text) {
                Some(Some(id)) => self.push_block(Block::Part(id)),
                Some(None) => {}
                None => {
                    let h = f.text.trim_end_matches('\n').to_string();
                    if !h.trim().is_empty() {
                        self.push_block(Block::Html(h));
                    }
                }
            },
            Open::Footnote(label) => {
                f.flush();
                self.footnotes.push(Footnote {
                    label,
                    blocks: f.blocks,
                });
            }
            Open::Table => {
                let (head, rows) = (f.head, f.rows);
                self.push_block(Block::Table { head, rows });
            }
            Open::TableHead => {
                // The head's cells come straight in, or in a row of their own.
                let cells = if f.cells.is_empty() {
                    f.rows.into_iter().next().unwrap_or_default()
                } else {
                    f.cells
                };
                if let Some(t) = self.stack.last_mut() {
                    t.head = cells;
                }
            }
            Open::Row => {
                if let Some(t) = self.stack.last_mut() {
                    t.rows.push(f.cells);
                }
            }
            Open::Cell => {
                if let Some(t) = self.stack.last_mut() {
                    t.cells.push(normalize(f.inlines));
                }
            }
            Open::Emphasis => self.push_inline(Inline::Emphasis(f.inlines)),
            Open::Strong => self.push_inline(Inline::Strong(f.inlines)),
            Open::Strike => self.push_inline(Inline::Delete(f.inlines)),
            Open::Link(url, LinkType::WikiLink { has_pothole }) => {
                let (target, heading) = split_heading(&url);
                let label = has_pothole.then(|| plain(&f.inlines));
                if !target.is_empty() {
                    self.push_inline(Inline::WikiLink { target, heading, label });
                } else {
                    self.push_inline(Inline::Text(format!("[[{url}]]")));
                }
            }
            Open::Link(url, _) => self.push_inline(Inline::Link {
                url,
                children: f.inlines,
            }),
            Open::Image(url, LinkType::WikiLink { has_pothole }) => {
                let (target, heading) = split_heading(&url);
                let words = has_pothole.then(|| plain(&f.inlines));
                self.push_inline(embed(target, heading, words));
            }
            Open::Image(url, _) => self.push_inline(Inline::Image {
                url,
                alt: plain(&f.inlines),
            }),
            Open::Skip => {
                let inl = f.inlines;
                self.top().inlines.extend(inl);
            }
        }
    }

    fn finish(mut self) -> MarkdownTree {
        while self.stack.len() > 1 {
            let start = self.stack.last().map_or(0, |f| f.start);
            self.end(TagEnd::Paragraph, start);
        }
        let mut root = self.stack.pop().unwrap_or_else(|| Frame::new(Open::Root));
        root.flush();
        MarkdownTree {
            blocks: root.blocks,
            footnotes: self.footnotes,
            positions: self.positions,
        }
    }
}

/// `Note#Heading` as the note and the heading.
fn split_heading(url: &str) -> (String, Option<String>) {
    match url.split_once('#') {
        Some((t, h)) => (
            t.trim().to_string(),
            Some(h.trim().to_string()).filter(|h| !h.is_empty()),
        ),
        None => (url.trim().to_string(), None),
    }
}

/// `![[...]]`: a note, an image file (a number after its bar its width, or width and height), or
/// another file.
fn embed(target: String, heading: Option<String>, words: Option<String>) -> Inline {
    let ending = target.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    let kind = match ending.as_deref() {
        Some(e) if IMAGE_ENDINGS.contains(&e) => {
            let (mut width, mut height, mut alt) = (None, None, None);
            if let Some(w) = words {
                let (a, b) = w.split_once('x').map_or((w.as_str(), None), |(a, b)| (a, Some(b)));
                match (a.trim().parse::<u32>(), b.map(|b| b.trim().parse::<u32>())) {
                    (Ok(x), None) => width = Some(x),
                    (Ok(x), Some(Ok(y))) => {
                        width = Some(x);
                        height = Some(y);
                    }
                    _ => alt = Some(w),
                }
            }
            EmbedKind::Image {
                alt: alt.unwrap_or_else(|| target.clone()),
                width,
                height,
            }
        }
        None | Some("md") => EmbedKind::Note,
        _ => EmbedKind::File,
    };
    Inline::Embed { kind, target, heading }
}

/// A paragraph's inlines read: a note embed or display math alone makes a block of its own, a part
/// marker alone a part.
fn paragraph(inlines: Vec<Inline>) -> Block {
    let inlines = normalize(inlines);
    let solid: Vec<&Inline> = inlines
        .iter()
        .filter(|i| !matches!(i, Inline::Text(t) if t.trim().is_empty()) && !matches!(i, Inline::SoftBreak))
        .collect();
    if solid.len() == 1 {
        match solid[0] {
            Inline::Embed {
                kind: EmbedKind::Note,
                target,
                heading,
            } => {
                return Block::Embed {
                    target: target.clone(),
                    heading: heading.clone(),
                };
            }
            Inline::Math(m) if m.starts_with('\u{0}') => return Block::Math(m[1..].to_string()),
            Inline::Part(id) => return Block::Part(id.clone()),
            _ => {}
        }
    }
    let inlines = inlines
        .into_iter()
        .map(|i| match i {
            Inline::Math(m) if m.starts_with('\u{0}') => Inline::Math(m[1..].to_string()),
            other => other,
        })
        .collect();
    Block::Paragraph(inlines)
}

/// A quote read: a callout where its first line starts `[!marker]`.
fn quote(mut blocks: Vec<Block>) -> Block {
    let Some(Block::Paragraph(first)) = blocks.first() else {
        return Block::Quote(blocks);
    };
    let Some(Inline::Text(t)) = first.first() else {
        return Block::Quote(blocks);
    };
    let Some(rest) = t.strip_prefix("[!") else {
        return Block::Quote(blocks);
    };
    let Some((marker, after)) = rest.split_once(']') else {
        return Block::Quote(blocks);
    };
    let marker = marker.to_lowercase();
    let Some(kind) = CalloutKind::of(&marker) else {
        return Block::Quote(blocks);
    };
    let (fold, after) = match after.chars().next() {
        Some('-') => (Some(false), &after[1..]),
        Some('+') => (Some(true), &after[1..]),
        _ => (None, after),
    };
    let after = after.trim_start().to_string();
    let Block::Paragraph(first) = blocks.remove(0) else {
        return Block::Quote(blocks);
    };
    // The title is the rest of the marker's line; the paragraph's other lines are the body's.
    let mut title: Vec<Inline> = Vec::new();
    if !after.is_empty() {
        title.push(Inline::Text(after));
    }
    let mut it = first.into_iter().skip(1);
    for i in it.by_ref() {
        if matches!(i, Inline::SoftBreak | Inline::Break) {
            break;
        }
        title.push(i);
    }
    let body: Vec<Inline> = it.collect();
    if !body.is_empty() {
        blocks.insert(0, Block::Paragraph(body));
    }
    let title = if title
        .iter()
        .all(|i| matches!(i, Inline::Text(t) if t.trim().is_empty()))
    {
        if CalloutKind::is_five(&marker) {
            None
        } else {
            let mut c = marker.chars();
            Some(vec![Inline::Text(
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default(),
            )])
        }
    } else {
        Some(title)
    };
    Block::Callout {
        kind,
        marker,
        title,
        fold,
        blocks,
    }
}

/// Text next to text made one, and the vault's tags and highlights read from it.
fn normalize(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut merged: Vec<Inline> = Vec::new();
    for i in inlines {
        match (merged.last_mut(), i) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (_, Inline::Emphasis(c)) => merged.push(Inline::Emphasis(normalize(c))),
            (_, Inline::Strong(c)) => merged.push(Inline::Strong(normalize(c))),
            (_, Inline::Delete(c)) => merged.push(Inline::Delete(normalize(c))),
            (_, i) => merged.push(i),
        }
    }
    let mut out = Vec::new();
    for i in merged {
        match i {
            Inline::Text(t) => out.extend(vault_text(&t)),
            other => out.push(other),
        }
    }
    out
}

/// A run of text with its highlights (`==words==`) and tags (`#tag`) read.
fn vault_text(t: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(k) = rest.find("==") {
        let after = &rest[k + 2..];
        let close = after.find("==").filter(|&e| {
            e > 0
                && !after.starts_with(char::is_whitespace)
                && !after[..e].ends_with(char::is_whitespace)
                && !after[..e].contains('\n')
        });
        match close {
            Some(e) if !rest[..k].ends_with('\\') => {
                out.extend(tags(&rest[..k]));
                out.push(Inline::Highlight(tags(&after[..e])));
                rest = &after[e + 2..];
            }
            _ => {
                out.extend(tags(&rest[..k + 2]));
                rest = after;
            }
        }
    }
    out.extend(tags(rest));
    // Text next to text again, where a highlight was not closed.
    let mut merged: Vec<Inline> = Vec::new();
    for i in out {
        match (merged.last_mut(), i) {
            (Some(Inline::Text(a)), Inline::Text(b)) => a.push_str(&b),
            (_, i) => merged.push(i),
        }
    }
    merged
}

/// A run of text with its tags read: `#` after the start, a space or an opening mark, then
/// letters, digits, `_`, `-` and `/`, at least one of them not a digit.
fn tags(t: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut words = String::new();
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let opens = i == 0 || chars[i - 1].is_whitespace() || "([{\"'".contains(chars[i - 1]);
        if c == '#' && opens && !(i > 0 && chars[i - 1] == '\\') {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].is_alphanumeric() || "_-/".contains(chars[j]) || is_mark(chars[j])) {
                j += 1;
            }
            let tag: String = chars[i + 1..j].iter().collect();
            if !tag.is_empty() && tag.chars().any(|c| !c.is_ascii_digit()) {
                if !words.is_empty() {
                    out.push(Inline::Text(std::mem::take(&mut words)));
                }
                out.push(Inline::Tag(tag));
                i = j;
                continue;
            }
        }
        words.push(c);
        i += 1;
    }
    if !words.is_empty() {
        out.push(Inline::Text(words));
    }
    out
}

/// A combining mark, read with the letter before it (`#हिंदी` is one tag).
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0900..=0x097F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

// The contract's mdast JSON.

fn children(n: &Value) -> impl Iterator<Item = &Value> {
    n["children"].as_array().into_iter().flatten()
}

fn str_of(n: &Value, k: &str) -> String {
    n[k].as_str().unwrap_or("").to_string()
}

/// Link definitions by their identifier, for references.
fn definitions(root: &Value) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    fn walk(n: &Value, out: &mut std::collections::HashMap<String, String>) {
        if n["type"] == "definition" {
            out.insert(str_of(n, "identifier").to_lowercase(), str_of(n, "url"));
        }
        for c in children(n) {
            walk(c, out);
        }
    }
    walk(root, &mut out);
    out
}

type Defs = std::collections::HashMap<String, String>;

/// A node's lines (`position.start.line`, `position.end.line`), and its children's in the tree's
/// paths: a quote's and a callout's blocks, a list's items and their blocks.
fn mdast_positions(n: &Value, path: Vec<u16>, defs: &Defs, out: &mut Vec<BlockLines>) {
    let line = |n: &Value, at: &str| n["position"][at]["line"].as_u64().map(|l| l as u32);
    if let (Some(start), Some(end)) = (line(n, "start"), line(n, "end")) {
        out.push(BlockLines {
            path: path.clone(),
            start,
            end,
        });
    }
    let blocks = |n: &Value, path: &[u16], out: &mut Vec<BlockLines>| {
        let mut k = 0u16;
        for c in children(n) {
            if c["type"] != "calloutTitle" && mdast_block(c, defs).is_some() {
                let mut p = path.to_vec();
                p.push(k);
                mdast_positions(c, p, defs, out);
                k += 1;
            }
        }
    };
    match n["type"].as_str() {
        Some("blockquote" | "callout") => blocks(n, &path, out),
        Some("list") => {
            for (i, item) in children(n).enumerate() {
                let mut p = path.clone();
                p.push(i as u16);
                if let (Some(start), Some(end)) = (line(item, "start"), line(item, "end")) {
                    out.push(BlockLines {
                        path: p.clone(),
                        start,
                        end,
                    });
                }
                blocks(item, &p, out);
            }
        }
        _ => {}
    }
}

fn mdast_blocks(n: &Value, defs: &Defs) -> Vec<Block> {
    children(n).filter_map(|c| mdast_block(c, defs)).collect()
}

fn mdast_inlines(n: &Value, defs: &Defs) -> Vec<Inline> {
    children(n).flat_map(|c| mdast_inline(c, defs)).collect()
}

fn mdast_block(n: &Value, defs: &Defs) -> Option<Block> {
    Some(match n["type"].as_str()? {
        "yaml" => Block::Frontmatter(str_of(n, "value")),
        "heading" => Block::Heading {
            level: n["depth"].as_u64().unwrap_or(1).clamp(1, 6) as u8,
            inlines: mdast_inlines(n, defs),
        },
        "paragraph" => Block::Paragraph(mdast_inlines(n, defs)),
        "thematicBreak" => Block::Rule,
        "blockquote" => Block::Quote(mdast_blocks(n, defs)),
        "list" => Block::List {
            start: n["ordered"]
                .as_bool()
                .unwrap_or(false)
                .then(|| n["start"].as_u64().unwrap_or(1)),
            items: children(n)
                .map(|i| ListItem {
                    task: i["checked"].as_bool(),
                    blocks: mdast_blocks(i, defs),
                })
                .collect(),
        },
        "code" => {
            let lang = n["lang"].as_str().map(str::to_string);
            if lang.as_deref() == Some("math") {
                Block::Math(str_of(n, "value"))
            } else {
                Block::Code {
                    lang,
                    code: str_of(n, "value"),
                }
            }
        }
        "math" => Block::Math(str_of(n, "value")),
        "html" => {
            let v = str_of(n, "value");
            let t = v.trim();
            if t.starts_with("<!--") && t.ends_with("-->") {
                return None;
            }
            Block::Html(v)
        }
        "table" => {
            let mut rows: Vec<Vec<Vec<Inline>>> = children(n)
                .map(|r| children(r).map(|c| mdast_inlines(c, defs)).collect())
                .collect();
            let head = if rows.is_empty() { Vec::new() } else { rows.remove(0) };
            Block::Table { head, rows }
        }
        "callout" => {
            let mut title = None;
            let mut blocks = Vec::new();
            for c in children(n) {
                if c["type"] == "calloutTitle" {
                    title = Some(mdast_inlines(c, defs));
                } else if let Some(b) = mdast_block(c, defs) {
                    blocks.push(b);
                }
            }
            let marker = str_of(n, "marker");
            let kind = n["kind"]
                .as_str()
                .and_then(CalloutKind::of)
                .or_else(|| CalloutKind::of(&marker))
                .unwrap_or(CalloutKind::Note);
            Block::Callout {
                kind,
                marker,
                title,
                fold: match n["fold"].as_str() {
                    Some("+") => Some(true),
                    Some("-") => Some(false),
                    _ => None,
                },
                blocks,
            }
        }
        "embed" if n["kind"] == "note" => Block::Embed {
            target: str_of(n, "target"),
            heading: n["heading"].as_str().map(str::to_string),
        },
        "part" => Block::Part(str_of(n, "id")),
        "definition" | "footnoteDefinition" => return None,
        _ => Block::Paragraph(mdast_inline(n, defs)),
    })
}

fn mdast_inline(n: &Value, defs: &Defs) -> Vec<Inline> {
    let one = match n["type"].as_str().unwrap_or("") {
        "text" => Inline::Text(str_of(n, "value")),
        "break" => Inline::Break,
        "emphasis" => Inline::Emphasis(mdast_inlines(n, defs)),
        "strong" => Inline::Strong(mdast_inlines(n, defs)),
        "delete" => Inline::Delete(mdast_inlines(n, defs)),
        "inlineCode" => Inline::Code(str_of(n, "value")),
        "inlineMath" => Inline::Math(str_of(n, "value")),
        "link" => Inline::Link {
            url: str_of(n, "url"),
            children: mdast_inlines(n, defs),
        },
        "linkReference" => Inline::Link {
            url: defs
                .get(&str_of(n, "identifier").to_lowercase())
                .cloned()
                .unwrap_or_default(),
            children: mdast_inlines(n, defs),
        },
        "image" => Inline::Image {
            url: str_of(n, "url"),
            alt: str_of(n, "alt"),
        },
        "imageReference" => Inline::Image {
            url: defs
                .get(&str_of(n, "identifier").to_lowercase())
                .cloned()
                .unwrap_or_default(),
            alt: str_of(n, "alt"),
        },
        "wikiLink" => Inline::WikiLink {
            target: str_of(n, "target"),
            heading: n["heading"].as_str().map(str::to_string),
            label: n["label"].as_str().map(str::to_string),
        },
        "embed" => {
            let target = str_of(n, "target");
            let heading = n["heading"].as_str().map(str::to_string);
            let kind = match n["kind"].as_str() {
                Some("image") => EmbedKind::Image {
                    alt: n["alt"].as_str().map_or_else(|| target.clone(), str::to_string),
                    width: n["width"].as_u64().map(|w| w as u32),
                    height: n["height"].as_u64().map(|h| h as u32),
                },
                Some("file") => EmbedKind::File,
                _ => EmbedKind::Note,
            };
            Inline::Embed { kind, target, heading }
        }
        "tag" => Inline::Tag(str_of(n, "tag")),
        "highlight" => Inline::Highlight(mdast_inlines(n, defs)),
        "footnoteReference" => Inline::FootnoteRef(str_of(n, "identifier")),
        "html" => {
            let v = str_of(n, "value");
            let t = v.trim();
            if t.starts_with("<!--") && t.ends_with("-->") {
                return Vec::new();
            }
            Inline::Html(v)
        }
        "part" => Inline::Part(str_of(n, "id")),
        _ => {
            if let Some(v) = n["value"].as_str() {
                Inline::Text(v.to_string())
            } else {
                return mdast_inlines(n, defs);
            }
        }
    };
    vec![one]
}
