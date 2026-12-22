//! Markdown view, from sokkel-design `parts/markdown-view`.
//!
//! A markdown text drawn as prose: headings, emphasis, lists and tasks, quotes, rules, tables,
//! footnotes, links, fenced code, callouts, math, links between notes and tags, frontmatter,
//! highlights, embeds and the app's own parts. The text is read once into its tree
//! ([`MarkdownTree::parse`], or a tree read elsewhere with [`MarkdownTree::from_mdast`]) and the
//! view draws the tree, holding it to what the app allows ([`MarkdownView::live`],
//! [`MarkdownView::link_schemes`], [`MarkdownView::allow_html`]).
//!
//! In cells (no `cells` note yet; sokkel-tui's reading, proposal c13). The body is the body role in
//! the body's ink. Blocks stand a blank row apart at both densities (the 8 px block gap is under a
//! row, but paragraphs with none between them read as one in a cell); a block's first child has
//! none above it. Headings take their level's text role at the view's scale (bold for h1 to h4,
//! h5 and h6 in the body's); a cell has one size, so the levels differ by role alone. A list is
//! two columns in (20 px), its marker in the inset: the `bullet` glyph, the number and a period, a
//! task item's box (`checkbox-off`, `checkbox-on`, read only); items stand with no row between (2
//! px). A quote is `rule-start` in `border-strong` down its rows, its text two columns in (12 px)
//! in `muted-foreground`. A rule is `rule` across in `border`. A table is drawn in its columns'
//! own widths, shrunk to the view when wider (a cell cannot scroll sideways inside itself) and its
//! cells' words wrapped: a column apart is the `box` glyphs' down in `border`, each cell padded a
//! column (10 px; 4 px down is no row), the head row on `muted` in the column-head role; there are
//! no rules across, since glyphs.json has no crossing. Code in a sentence is on `muted` (chip and
//! wash; plain has none, and wash none inside a table). A fence is a box in `border` (radius
//! `radius-surface`) with its language at the top's start and the copy at its end, its code a
//! column in, highlighted in the `code-*` colors by a small reader of keywords, strings, numbers
//! and comments, each line cut at the box's edge (it cannot scroll sideways). A diagram and display
//! math are drawn as their source in such a box (a cell draws neither). A link is `primary-ink`
//! underlined; one whose scheme is not allowed, and every link while not live, its words. A link
//! to a note that does not exist is `muted-foreground` (a cell has no 60 percent). A tag is on its
//! paint's ground in `primary-ink`. An image is its alt text and its address in `muted-foreground`:
//! a cell draws no picture. A note embed the app does not draw is its link in a box in `border`;
//! one it draws ([`MarkdownView::embed`]) takes `rule-start` in `border-strong` down the rows the
//! app asked for, two columns in. A callout is a box in its kind's edge on its kind's ground, padded
//! a column (12 px; 10 px down is no row), its icon at the start and its title a column after it in
//! the kind's ink, its body under the title; a folding one has its chevron at the title row's end.
//! A highlight is on `mark`; a search's matches on `searchMark` in its ink. A mention
//! ([`MarkdownView::mentions`]) is `@handle` as a chip on its paint's ground in `primary-ink`,
//! padded a column each side; one naming the reader is the piece `mentionMe` (`warning/20` in
//! `foreground`). In sixteen colors a mention's faint wash would leave it no ground and its ink
//! the terminal's own in a light theme, so the chip takes its ink's index as its ground (T1), its
//! words in whichever of the terminal's two colors reads on it. Its 500 weight is not bold in a
//! cell (the spec's `cells` note). With [`MarkdownView::mentions`]'s `open` it is a
//! stop, the person's name its tip, Enter following them ([`MarkdownEvent::Mention`]). A part
//! ([`MarkdownView::part`]) is the rows the app asked for, a blank row above and below (12 px); one
//! whose marker stands in a sentence is drawn under that sentence's block (a paragraph, a list item,
//! a table), as a cell cannot set it among a line's words (decision 13, f92). With
//! [`MarkdownView::allow_html`], HTML is drawn in markdown's own looks (decision 13, f93): a script
//! and a style dropped with their content, `br` a line break, `blockquote` a quote, `pre` a code
//! block, `table` a table, an `input` checkbox a task's box, `mark` highlighted, an element markdown
//! has no look for its words. The
//! footnotes follow a rule, numbered. The caret is `focus-mark` in `foreground` after the last
//! words (a cell does not pulse).
//!
//! Keyboard focus moves through the links, the copies and the folding titles in the text's order.
//! A focused link is drawn in reverse video (a ring beside it would cover the words beside it);
//! a copy and a folding title, one-row controls, take `focus-ring-start` and `focus-ring-end` in
//! `ring`. In sixteen colors a focused mention is reverse video on the terminal's own colors; the
//! reader's own (`mentionMe`), reverse video at rest there, takes the ring in its padding columns
//! instead, its words still reversed. The view scrolls itself: it draws only the rows in its room, from
//! [`MarkdownState::top`], and keeps the focused stop in view; [`MarkdownView::height`] measures it
//! for a [`crate::Scroll`] instead.

use crate::glyphs::Glyphs;
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::markdown_html as html;
use crate::markdown_tree::{
    Block, CalloutKind, EmbedKind, Inline, ListItem, MarkdownTree, plain, plain_in, wiki_words,
};
pub use crate::mention_list::MentionPerson;
use crate::mention_list::find_mentions;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::StatefulWidget;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// The words a markdown view says, with the spec's English defaults: the callouts' titles, and
/// the code blocks' copy (parts/code-block's words).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownWords {
    pub note: String,
    pub tip: String,
    pub important: String,
    pub warning: String,
    pub caution: String,
    pub copy: String,
    pub copied: String,
}

impl Default for MarkdownWords {
    fn default() -> MarkdownWords {
        MarkdownWords {
            note: "Note".into(),
            tip: "Tip".into(),
            important: "Important".into(),
            warning: "Warning".into(),
            caution: "Caution".into(),
            copy: "Copy".into(),
            copied: "Copied".into(),
        }
    }
}

impl MarkdownWords {
    pub fn kind(&self, kind: CalloutKind) -> &str {
        match kind {
            CalloutKind::Note => &self.note,
            CalloutKind::Tip => &self.tip,
            CalloutKind::Important => &self.important,
            CalloutKind::Warning => &self.warning,
            CalloutKind::Caution => &self.caution,
        }
    }
}

/// The headings' sizes: within a message, or a document's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkdownScale {
    #[default]
    Message,
    Document,
}

/// How code in a sentence is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InlineCode {
    #[default]
    Chip,
    Plain,
    Wash,
}

/// What becomes of a frontmatter block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrontmatterMode {
    #[default]
    Hide,
    /// Shown above the text as YAML code.
    Show,
    /// Read as markdown: a rule and a heading.
    Markdown,
}

/// Where the prose stands with a measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MeasureAlign {
    #[default]
    Start,
    Center,
}

/// What a key or a press did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownEvent {
    Ignored,
    /// Focus moved, or the view scrolled.
    Moved,
    /// A link was followed: its address.
    Link(String),
    /// A link between notes was followed (`onOpen`): its note and heading.
    Open {
        target: String,
        heading: Option<String>,
    },
    /// A tag was followed (`onTag`).
    Tag(String),
    /// A mention was followed (`mentions.onOpen`): the person's id.
    Mention(String),
    /// A code block's copy was pressed: the code, for the app to put on the clipboard.
    Copy(String),
    /// A folding callout was folded (false) or opened, by its place among the callouts.
    Fold(usize, bool),
}

/// A view's state, kept by the app between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownState {
    /// The first row in view.
    pub top: u16,
    /// The stop with focus, by its place in the text's order.
    pub focus: Option<usize>,
    /// Focus was reached by the keyboard.
    pub keyboard: bool,
    /// Folding callouts the reader turned, by their place among the callouts: true open.
    pub folds: HashMap<usize, bool>,
    /// The code block last copied, by its place among the code blocks: its copy says copied.
    pub copied: Option<usize>,
    /// Where it was last drawn.
    pub area: Rect,
    /// The line it was last opened at (`line`), with the text it was opened in (a hash).
    pub opened: Option<(u32, u64)>,
    /// The block that line reached, by its path in the tree, and when (the app's clock, ms): it is
    /// marked for 2 seconds, and the next Tab moves to the first stop at it or after.
    pub reached: Option<(Vec<u16>, u64)>,
}

impl MarkdownState {
    pub fn new() -> MarkdownState {
        MarkdownState::default()
    }
}

/// What a stop does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Act {
    Link(String),
    Open(String, Option<String>),
    Tag(String),
    Mention(String, String),
    Copy(usize, String),
    Fold(usize, bool),
}

/// A stop: what it does, the cells it covers, and whether it is a one-row control (a ring) or
/// words in a sentence (reverse video).
#[derive(Debug, Clone)]
struct Stop {
    act: Act,
    spans: Vec<(usize, u16, u16)>,
    control: bool,
}

/// One row of the laid-out text.
#[derive(Debug, Clone, Default)]
struct Line {
    fills: Vec<(u16, u16, Rgba)>,
    spans: Vec<(u16, String, Style)>,
}

/// A decoration every row takes while it is open: a quote's rule, a callout's edges and ground.
#[derive(Debug, Clone)]
enum Deco {
    Glyph(u16, &'static str, Style),
    Fill(u16, u16, Rgba),
}

/// The text laid out in rows, with its stops and the app's slots.
#[derive(Debug, Default)]
struct Canvas {
    lines: Vec<Line>,
    /// The path of the block being laid, and whether blocks' rows are kept (not in footnotes).
    path: Vec<u16>,
    unkept: bool,
    /// Each block's rows by its path in the tree.
    spots: Vec<(Vec<u16>, usize, usize)>,
    decos: Vec<Deco>,
    stops: Vec<Stop>,
    slots: Vec<(Slot, usize, u16, u16, u16)>,
    callouts: usize,
    codes: usize,
    /// Footnote labels by their number.
    notes: Vec<String>,
    /// While a list item is laid, the parts its sentences mark, drawn under the item.
    deferred: Option<Vec<String>>,
}

/// Room the app draws in: a part by its ID, a note embed by its target.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Slot {
    Part(String),
    Embed(String),
}

impl Canvas {
    fn row(&mut self) -> usize {
        let mut l = Line::default();
        for d in &self.decos {
            match d {
                Deco::Glyph(x, g, st) => l.spans.push((*x, (*g).to_string(), *st)),
                Deco::Fill(x, w, c) => l.fills.push((*x, *w, *c)),
            }
        }
        self.lines.push(l);
        self.lines.len() - 1
    }

    fn put(&mut self, row: usize, x: u16, s: impl Into<String>, st: Style) {
        if let Some(l) = self.lines.get_mut(row) {
            l.spans.push((x, s.into(), st));
        }
    }

    fn fill(&mut self, row: usize, x: u16, w: u16, c: Rgba) {
        if let Some(l) = self.lines.get_mut(row) {
            l.fills.push((x, w, c));
        }
    }
}

/// A piece of a sentence: its words, its style and the stop it belongs to.
type Run = (String, Style, Option<usize>);

/// How a block's inlines are drawn: their ink and what stands under them.
#[derive(Debug, Clone, Copy)]
struct Ctx {
    x: u16,
    w: u16,
    ink: Rgba,
    role: TextRole,
    in_table: bool,
    /// Inside a link: no mention is read.
    in_link: bool,
    prose_w: u16,
}

/// The words a `[[link]]` with no label of its own shows (`links.label`): the app's, from the
/// link's target and heading. `None` or empty words keep the link's own.
#[derive(Clone)]
pub struct LinkLabel<'a>(std::rc::Rc<LabelFn<'a>>);

/// What `links.label` asks: the target and the heading, giving the words or none.
type LabelFn<'a> = dyn Fn(&str, Option<&str>) -> Option<String> + 'a;

impl std::fmt::Debug for LinkLabel<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LinkLabel")
    }
}

/// A markdown view. Build it each frame over the tree and draw it with its state.
#[derive(Debug, Clone)]
pub struct MarkdownView<'a> {
    look: &'a Look,
    tree: &'a MarkdownTree,
    scale: MarkdownScale,
    inline_code: InlineCode,
    frontmatter: FrontmatterMode,
    streaming: bool,
    caret: bool,
    allow_html: bool,
    link_schemes: Option<Vec<String>>,
    inline: bool,
    heading_offset: u8,
    math: bool,
    measure: bool,
    measure_align: MeasureAlign,
    parts: HashMap<String, u16>,
    embeds: HashMap<String, u16>,
    missing: HashSet<String>,
    label: Option<LinkLabel<'a>>,
    live: bool,
    highlight: Option<String>,
    mentions: Vec<MentionPerson>,
    me: Option<String>,
    open_mentions: bool,
    surface: &'static str,
    words: MarkdownWords,
    line: Option<(u32, u64)>,
}

impl<'a> MarkdownView<'a> {
    pub fn new(look: &'a Look, tree: &'a MarkdownTree) -> MarkdownView<'a> {
        MarkdownView {
            look,
            tree,
            scale: MarkdownScale::Message,
            inline_code: InlineCode::Chip,
            frontmatter: FrontmatterMode::Hide,
            streaming: false,
            caret: false,
            allow_html: false,
            link_schemes: None,
            inline: false,
            heading_offset: 0,
            math: true,
            measure: false,
            measure_align: MeasureAlign::Start,
            parts: HashMap::new(),
            embeds: HashMap::new(),
            missing: HashSet::new(),
            label: None,
            live: true,
            highlight: None,
            mentions: Vec::new(),
            me: None,
            open_mentions: false,
            surface: "background",
            words: MarkdownWords::default(),
            line: None,
        }
    }

    pub fn scale(mut self, scale: MarkdownScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn inline_code(mut self, how: InlineCode) -> Self {
        self.inline_code = how;
        self
    }

    pub fn frontmatter(mut self, mode: FrontmatterMode) -> Self {
        self.frontmatter = mode;
        self
    }

    /// The text is still arriving.
    pub fn streaming(mut self, on: bool) -> Self {
        self.streaming = on;
        self
    }

    /// While streaming, a caret after the last words.
    pub fn caret(mut self, on: bool) -> Self {
        self.caret = on;
        self
    }

    /// Raw HTML is read into markdown's own looks, a script and a style dropped with their content
    /// and an element with no look its words; off, it is shown as typed.
    pub fn allow_html(mut self, on: bool) -> Self {
        self.allow_html = on;
        self
    }

    /// The schemes a link may have to be live (`relative` for a path, a query or a fragment).
    /// Without it any is, but `javascript:`, `vbscript:` and `data:` never are.
    pub fn link_schemes<S: Into<String>>(mut self, schemes: impl IntoIterator<Item = S>) -> Self {
        self.link_schemes = Some(schemes.into_iter().map(Into::into).collect());
        self
    }

    /// Only the content of paragraphs, one after the other, for a line of help.
    pub fn inline(mut self, on: bool) -> Self {
        self.inline = on;
        self
    }

    /// Moves every heading down this many levels, to h6 at most.
    pub fn heading_offset(mut self, levels: u8) -> Self {
        self.heading_offset = levels;
        self
    }

    /// Off, math is drawn as the dollars and words it was written with.
    pub fn math(mut self, on: bool) -> Self {
        self.math = on;
        self
    }

    /// Holds paragraphs, lists, quotes and headings to the theme's reading measure.
    pub fn measure(mut self, on: bool, align: MeasureAlign) -> Self {
        self.measure = on;
        self.measure_align = align;
        self
    }

    /// The app's part for `<!-- part:ID -->`, `rows` tall: see [`MarkdownView::slots`].
    pub fn part(mut self, id: impl Into<String>, rows: u16) -> Self {
        self.parts.insert(id.into(), rows);
        self
    }

    /// The app draws the note `target` where it is embedded, `rows` tall (links.embed).
    pub fn embed(mut self, target: impl Into<String>, rows: u16) -> Self {
        self.embeds.insert(target.into(), rows);
        self
    }

    /// Notes that do not exist (links.exists): their links drawn quiet.
    pub fn missing_notes<S: Into<String>>(mut self, notes: impl IntoIterator<Item = S>) -> Self {
        self.missing = notes.into_iter().map(Into::into).collect();
        self
    }

    /// The words a `[[link]]` with no label of its own shows, and a note embed drawn as its framed
    /// link (`links.label`): such as a note's title for its path. A link with a label of its own
    /// (`[[target|words]]`) keeps it, and `None` or empty words keep the link's own. The words are
    /// drawn as text; the link still opens, and says in the status line, its target.
    pub fn link_label(mut self, label: impl Fn(&str, Option<&str>) -> Option<String> + 'a) -> Self {
        self.label = Some(LinkLabel(std::rc::Rc::new(label)));
        self
    }

    /// A link's words: its own label, else the app's, else its target and heading.
    fn link_words(&self, target: &str, heading: Option<&str>, label: Option<&str>) -> String {
        let given = match (label, &self.label) {
            (None, Some(f)) => (f.0)(target, heading).filter(|w| !w.is_empty()),
            _ => None,
        };
        wiki_words(target, heading, label.or(given.as_deref()), self.glyphs().chevron)
    }

    /// False draws every link as its words, for a text set inside something pressed as a whole.
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }

    /// Draws each `@handle` of these people as a chip (`mentions`), the reader's own (`me`, an id)
    /// on the warning wash; with `open` each is a stop that follows the person (`onOpen`).
    pub fn mentions(mut self, people: impl IntoIterator<Item = MentionPerson>, me: Option<&str>, open: bool) -> Self {
        self.mentions = people.into_iter().collect();
        self.me = me.map(String::from);
        self.open_mentions = open;
        self
    }

    /// Opens the text at this line of its source, 1-based (`line`), `now_ms` the app's clock: once
    /// drawn, the innermost block written across the line (or the first after it) is scrolled into
    /// view and marked as reached (`reached`, on `warning/10`) for 2 seconds. It opens again when
    /// the line or the text changes, never on a draw for anything else. In cells the block is no
    /// stop of its own: the focus leaves the stops, and the next Tab moves to the first at it.
    pub fn line(mut self, line: u32, now_ms: u64) -> Self {
        self.line = Some((line, now_ms));
        self
    }

    /// Marks each place these words stand, in any case, outside code and math.
    pub fn highlight(mut self, words: impl Into<String>) -> Self {
        let w = words.into();
        self.highlight = (!w.trim().is_empty()).then_some(w);
        self
    }

    /// The surface it stands on: `background` (the default), `card`, `popover` or `sidebar`.
    pub fn surface(mut self, surface: &'static str) -> Self {
        self.surface = surface;
        self
    }

    pub fn words(mut self, words: MarkdownWords) -> Self {
        self.words = words;
        self
    }

    fn paint(&self, key: &str, field: &str, or: &str) -> Rgba {
        self.look
            .paint_on(&format!("markdown-view.{key}"), field, self.surface)
            .unwrap_or_else(|| self.look.color(or))
    }

    fn glyphs(&self) -> &'static Glyphs {
        self.look.glyphs()
    }

    /// Whether a link's address may be live.
    fn allowed(&self, url: &str) -> bool {
        if !self.live {
            return false;
        }
        let scheme = url
            .split_once(':')
            .filter(|(s, _)| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)))
            .map(|(s, _)| s.to_lowercase());
        if matches!(scheme.as_deref(), Some("javascript" | "vbscript" | "data")) {
            return false;
        }
        match &self.link_schemes {
            None => true,
            Some(list) => match scheme {
                Some(s) => list.iter().any(|l| l.eq_ignore_ascii_case(&s)),
                None => list.iter().any(|l| l == "relative"),
            },
        }
    }

    fn heading_role(&self, level: u8) -> TextRole {
        match (self.scale, level) {
            (MarkdownScale::Message, 1) => TextRole::DetailTitle,
            (MarkdownScale::Message, 2 | 3) => TextRole::SectionTitle,
            (MarkdownScale::Message, 4) => TextRole::Head,
            (MarkdownScale::Document, 1) => TextRole::PageTitle,
            (MarkdownScale::Document, 2) => TextRole::DetailTitle,
            (MarkdownScale::Document, 3) => TextRole::SectionTitle,
            (MarkdownScale::Document, 4) => TextRole::Head,
            _ => TextRole::Body,
        }
    }

    /// The text laid out at `width`.
    fn lay(&self, state: &MarkdownState, width: u16) -> Canvas {
        let mut c = Canvas::default();
        let measure = self
            .look
            .word("reading-measure")
            .and_then(|m| m.trim_end_matches("ch").parse::<u16>().ok())
            .unwrap_or(68);
        let prose_w = if self.measure { width.min(measure) } else { width };
        let x = if self.measure && self.measure_align == MeasureAlign::Center {
            (width - prose_w) / 2
        } else {
            0
        };
        let ctx = Ctx {
            x,
            w: if self.measure && self.measure_align == MeasureAlign::Center {
                prose_w
            } else {
                width
            },
            ink: self.paint("base.rest.body", "ink", "foreground"),
            role: TextRole::Body,
            in_table: false,
            in_link: false,
            prose_w,
        };
        let full = Ctx { x: 0, w: width, ..ctx };
        // Footnotes are numbered in the order they are first referred to.
        let mut blocks: Vec<Block> = Vec::new();
        let mut ids: Vec<Option<u16>> = Vec::new();
        for (i, b) in self.tree.blocks.iter().enumerate() {
            match b {
                Block::Frontmatter(f) => match self.frontmatter {
                    FrontmatterMode::Hide => {}
                    FrontmatterMode::Show => {
                        blocks.push(Block::Code {
                            lang: Some("yaml".into()),
                            code: f.clone(),
                        });
                        ids.push(Some(i as u16));
                    }
                    FrontmatterMode::Markdown => {
                        let more = MarkdownTree::parse(&format!("---\n\n{f}\n---\n")).blocks;
                        ids.extend(more.iter().map(|_| None));
                        blocks.extend(more);
                    }
                },
                other => {
                    blocks.push(other.clone());
                    ids.push(Some(i as u16));
                }
            }
        }
        if self.inline {
            for b in &blocks {
                let inl = inline_of(b);
                if !inl.is_empty() {
                    self.flow(&mut c, state, &inl, ctx);
                    self.parts_under(&mut c, &inl, full);
                }
            }
        } else {
            self.blocks_of(&mut c, state, &blocks, Some(&ids), ctx, full);
            c.unkept = true;
            if !self.tree.footnotes.is_empty() && !c.notes.is_empty() {
                c.row();
                let rule = c.row();
                let ink = self.paint("base.rest.rule", "edge", "border");
                c.put(
                    rule,
                    0,
                    self.glyphs().rule.repeat(width as usize),
                    Style::new().fg(self.look.terminal(ink)),
                );
                let notes = c.notes.clone();
                for (n, label) in notes.iter().enumerate() {
                    if let Some(f) = self.tree.footnotes.iter().find(|f| &f.label == label) {
                        let num = format!("{}.", n + 1);
                        let w = text::width(&num) as u16 + 1;
                        let start = c.lines.len();
                        self.blocks(
                            &mut c,
                            state,
                            &f.blocks,
                            Ctx {
                                x: ctx.x + w,
                                w: ctx.w.saturating_sub(w),
                                ..ctx
                            },
                            full,
                        );
                        if start < c.lines.len() {
                            c.put(
                                start,
                                ctx.x,
                                num,
                                TextRole::Body.style(self.look).fg(self.look.terminal(ctx.ink)),
                            );
                        }
                    }
                }
            }
        }
        if self.streaming && self.caret {
            if c.lines.is_empty() {
                c.row();
            }
            let last = c.lines.len() - 1;
            let end = c.lines[last]
                .spans
                .iter()
                .map(|(x, s, _)| x + text::width(s) as u16)
                .max()
                .unwrap_or(0);
            let st = Style::new().fg(self.look.terminal(self.look.color("foreground")));
            c.put(last, end, self.glyphs().focus_mark, st);
        }
        c
    }

    /// Blocks one under the other, a blank row apart.
    fn blocks(&self, c: &mut Canvas, state: &MarkdownState, blocks: &[Block], ctx: Ctx, full: Ctx) {
        self.blocks_of(c, state, blocks, None, ctx, full);
    }

    /// Blocks one under the other, their places in the tree `ids` (their order where none).
    fn blocks_of(
        &self,
        c: &mut Canvas,
        state: &MarkdownState,
        blocks: &[Block],
        ids: Option<&[Option<u16>]>,
        ctx: Ctx,
        full: Ctx,
    ) {
        let mut first = true;
        for (k, b) in blocks.iter().enumerate() {
            let before = c.lines.len();
            if !first {
                c.row();
            }
            let drawn = c.lines.len();
            let id = ids.map_or(Some(k as u16), |v| v.get(k).copied().flatten());
            c.path.push(id.unwrap_or(u16::MAX));
            self.block(c, state, b, ctx, full);
            if !c.unkept && id.is_some() && c.lines.len() > drawn {
                c.spots.push((c.path.clone(), drawn, c.lines.len()));
            }
            c.path.pop();
            if c.lines.len() == drawn {
                // Nothing drawn (a comment, a hidden part): no gap for it.
                c.lines.truncate(before);
            } else {
                first = false;
            }
        }
    }

    fn block(&self, c: &mut Canvas, state: &MarkdownState, b: &Block, ctx: Ctx, full: Ctx) {
        let look = self.look;
        let t = |x| look.terminal(x);
        let glyphs = self.glyphs();
        let prose = Ctx {
            w: ctx.w.min(ctx.prose_w.max(1)),
            ..ctx
        };
        match b {
            Block::Frontmatter(_) => {}
            Block::Heading { level, inlines } => {
                let level = (*level + self.heading_offset).min(6);
                let role = self.heading_role(level);
                self.flow(c, state, inlines, Ctx { role, ..prose });
                self.parts_under(c, inlines, full);
            }
            Block::Paragraph(inlines) => {
                self.flow(c, state, inlines, prose);
                self.parts_under(c, inlines, full);
            }
            Block::List { start, items } => self.list(c, state, *start, items, prose, full),
            Block::Quote(blocks) => {
                let edge = self.paint("base.rest.quote", "edge", "border-strong");
                let ink = self.paint("base.rest.quote", "ink", "muted-foreground");
                c.decos
                    .push(Deco::Glyph(ctx.x, glyphs.rule_start, Style::new().fg(t(edge))));
                let inner = Ctx {
                    x: ctx.x + 2,
                    w: ctx.w.saturating_sub(2),
                    prose_w: ctx.prose_w.saturating_sub(2),
                    ink,
                    ..ctx
                };
                self.blocks(
                    c,
                    state,
                    blocks,
                    inner,
                    Ctx {
                        x: full.x + 2,
                        w: full.w.saturating_sub(2),
                        ink,
                        ..full
                    },
                );
                c.decos.pop();
            }
            Block::Callout {
                kind,
                title,
                fold,
                blocks,
                ..
            } => self.callout(c, state, *kind, title.as_deref(), *fold, blocks, ctx),
            Block::Code { lang, code } => self.fence(c, state, lang.as_deref(), code, full, true),
            Block::Math(m) => {
                if self.math {
                    self.fence(c, state, Some("math"), m, full, false);
                } else {
                    self.flow(c, state, &[Inline::Text(format!("$${m}$$"))], prose);
                }
            }
            Block::Rule => {
                let r = c.row();
                let ink = self.paint("base.rest.rule", "edge", "border");
                c.put(r, ctx.x, glyphs.rule.repeat(ctx.w as usize), Style::new().fg(t(ink)));
            }
            Block::Table { head, rows } => {
                if self.allow_html {
                    // HTML in a cell read before the columns are measured.
                    let read = |cells: &[Vec<Inline>]| -> Vec<Vec<Inline>> {
                        cells
                            .iter()
                            .map(|i| {
                                if html::has_html(i) {
                                    html::inlines(i, glyphs)
                                } else {
                                    i.clone()
                                }
                            })
                            .collect()
                    };
                    let head = read(head);
                    let rows: Vec<_> = rows.iter().map(|r| read(r)).collect();
                    self.table(c, &head, &rows, full);
                } else {
                    self.table(c, head, rows, full);
                }
                let cells: Vec<Inline> = head.iter().chain(rows.iter().flatten()).flatten().cloned().collect();
                self.parts_under(c, &cells, full);
            }
            Block::Html(h) if self.allow_html => self.blocks(c, state, &html::blocks(h, glyphs), ctx, full),
            Block::Html(h) => {
                for line in h.lines() {
                    self.flow(c, state, &[Inline::Text(line.to_string())], prose);
                }
            }
            Block::Embed { target, heading } => {
                if let Some(&rows) = self.embeds.get(target) {
                    let edge = self.paint("base.rest.embedRule", "edge", "border-strong");
                    c.decos
                        .push(Deco::Glyph(ctx.x, glyphs.rule_start, Style::new().fg(t(edge))));
                    let first = c.lines.len();
                    for _ in 0..rows.max(1) {
                        c.row();
                    }
                    c.decos.pop();
                    c.slots.push((
                        Slot::Embed(target.clone()),
                        first,
                        ctx.x + 2,
                        ctx.w.saturating_sub(2),
                        rows.max(1),
                    ));
                } else {
                    // The note's link in a frame.
                    let words = self.link_words(target, heading.as_deref(), None);
                    let w = (text::width(&words) as u16 + 4).min(ctx.w);
                    let edge = self.paint("base.rest.embedFrame", "edge", "border");
                    let b = look.box_glyphs("radius-surface");
                    let est = Style::new().fg(t(edge));
                    let top = c.row();
                    c.put(
                        top,
                        ctx.x,
                        format!(
                            "{}{}{}",
                            b.top_start,
                            b.across.repeat(w.saturating_sub(2) as usize),
                            b.top_end
                        ),
                        est,
                    );
                    let mid = c.row();
                    c.put(mid, ctx.x, b.down, est);
                    c.put(mid, ctx.x + w.saturating_sub(1), b.down, est);
                    let inner = Ctx {
                        x: ctx.x + 2,
                        w: w.saturating_sub(4),
                        ..prose
                    };
                    let link = Inline::WikiLink {
                        target: target.clone(),
                        heading: heading.clone(),
                        label: None,
                    };
                    let mut runs = Vec::new();
                    self.runs(c, &[link], inner, Style::new(), &mut runs);
                    let mut x = inner.x;
                    for (s, st, stop) in runs {
                        let s = text::truncate(&s, inner.w as usize, glyphs.ellipsis);
                        let sw = text::width(&s) as u16;
                        c.put(mid, x, s, st);
                        if let Some(k) = stop {
                            c.stops[k].spans.push((mid, x, sw));
                        }
                        x += sw;
                    }
                    let bot = c.row();
                    c.put(
                        bot,
                        ctx.x,
                        format!(
                            "{}{}{}",
                            b.bottom_start,
                            b.across.repeat(w.saturating_sub(2) as usize),
                            b.bottom_end
                        ),
                        est,
                    );
                }
            }
            Block::Part(id) => {
                if let Some(&rows) = self.parts.get(id) {
                    let first = c.lines.len();
                    for _ in 0..rows.max(1) {
                        c.row();
                    }
                    c.slots
                        .push((Slot::Part(id.clone()), first, full.x, full.w, rows.max(1)));
                }
            }
        }
    }

    /// The parts a sentence marks, drawn under its block (sokkel-design decision 13, f92): a cell
    /// cannot set a part among a line's words. In a list item they wait for the item's end.
    fn parts_under(&self, c: &mut Canvas, inlines: &[Inline], full: Ctx) {
        let mut ids = Vec::new();
        parts_in(inlines, &mut ids);
        match &mut c.deferred {
            Some(d) => d.extend(ids),
            None => self.slots_under(c, &ids, full),
        }
    }

    /// The app's parts by their IDs, each a blank row under what stands above it (12 px), at the
    /// block's full width.
    fn slots_under(&self, c: &mut Canvas, ids: &[String], full: Ctx) {
        for id in ids {
            if let Some(&rows) = self.parts.get(id) {
                c.row();
                let first = c.lines.len();
                for _ in 0..rows.max(1) {
                    c.row();
                }
                c.slots
                    .push((Slot::Part(id.clone()), first, full.x, full.w, rows.max(1)));
            }
        }
    }

    fn list(&self, c: &mut Canvas, state: &MarkdownState, start: Option<u64>, items: &[ListItem], ctx: Ctx, full: Ctx) {
        let look = self.look;
        let glyphs = self.glyphs();
        let markers: Vec<String> = items
            .iter()
            .enumerate()
            .map(|(i, it)| match (it.task, start) {
                (Some(true), _) => glyphs.checkbox_on.to_string(),
                (Some(false), _) => glyphs.checkbox_off.to_string(),
                (None, Some(n)) => format!("{}.", n + i as u64),
                (None, None) => glyphs.bullet.to_string(),
            })
            .collect();
        let inset = (markers.iter().map(|m| text::width(m)).max().unwrap_or(1) as u16 + 1).max(2);
        for (k, (it, marker)) in items.iter().zip(markers).enumerate() {
            c.path.push(k as u16);
            let first = c.lines.len();
            let inner = Ctx {
                x: ctx.x + inset,
                w: ctx.w.saturating_sub(inset),
                prose_w: ctx.prose_w.saturating_sub(inset),
                ..ctx
            };
            let inner_full = Ctx {
                x: full.x + inset,
                w: full.w.saturating_sub(inset),
                ..full
            };
            // A part marked in the item's sentences is drawn under the item.
            let outer = c.deferred.replace(Vec::new());
            self.blocks(c, state, &it.blocks, inner, inner_full);
            if c.lines.len() == first {
                c.row();
            }
            let ids = std::mem::replace(&mut c.deferred, outer).unwrap_or_default();
            self.slots_under(c, &ids, inner_full);
            let ink = match it.task {
                Some(_) => look.color("muted-foreground"),
                None => ctx.ink,
            };
            c.put(first, ctx.x, marker, TextRole::Body.style(look).fg(look.terminal(ink)));
            if !c.unkept {
                c.spots.push((c.path.clone(), first, c.lines.len()));
            }
            c.path.pop();
        }
    }

    /// The rows of the block a line reached: its own, else its nearest drawn container's.
    fn reached_rows(&self, c: &Canvas, state: &MarkdownState) -> Option<(usize, usize)> {
        let (path, _) = state.reached.as_ref()?;
        (1..=path.len()).rev().find_map(|n| {
            c.spots
                .iter()
                .find(|(p, _, _)| p.as_slice() == &path[..n])
                .map(|&(_, a, b)| (a, b))
        })
    }

    /// Opens the text at its `line` where the line or the text changed since it was last opened.
    fn open_line(&self, state: &mut MarkdownState) -> bool {
        let Some((line, now)) = self.line else {
            return false;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.tree.hash(&mut h);
        let key = (line, h.finish());
        if state.opened == Some(key) {
            return false;
        }
        state.opened = Some(key);
        let Some(at) = self.tree.block_at(line) else {
            return false;
        };
        state.reached = Some((at.path.clone(), now));
        state.focus = None;
        state.keyboard = false;
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn callout(
        &self,
        c: &mut Canvas,
        state: &MarkdownState,
        kind: CalloutKind,
        title: Option<&[Inline]>,
        fold: Option<bool>,
        blocks: &[Block],
        ctx: Ctx,
    ) {
        let look = self.look;
        let t = |x| look.terminal(x);
        let glyphs = self.glyphs();
        let key = format!("{}.rest.container", kind.key());
        let ground = self.paint(&key, "ground", "muted");
        let edge = self.paint(&key, "edge", "border");
        let ink = self.paint(&key, "ink", "foreground");
        let index = c.callouts;
        c.callouts += 1;
        let open = fold.map(|f| state.folds.get(&index).copied().unwrap_or(f));
        let w = ctx.w.max(6);
        let b = look.box_glyphs("radius-surface");
        let est = Style::new().fg(t(edge));
        let top = c.row();
        c.put(
            top,
            ctx.x,
            format!("{}{}{}", b.top_start, b.across.repeat(w as usize - 2), b.top_end),
            est,
        );
        c.decos.push(Deco::Fill(ctx.x + 1, w - 2, ground));
        c.decos.push(Deco::Glyph(ctx.x, b.down, est));
        c.decos.push(Deco::Glyph(ctx.x + w - 1, b.down, est));
        let icon = match kind {
            CalloutKind::Note => glyphs.info,
            CalloutKind::Tip => glyphs.circle_check,
            CalloutKind::Important => glyphs.issue_critical,
            CalloutKind::Warning => glyphs.issue_warning,
            CalloutKind::Caution => glyphs.issue_critical,
        };
        let row = c.row();
        let ix = ctx.x + 2;
        c.put(row, ix, icon, Style::new().fg(t(ink)));
        let tx = ix + text::width(icon) as u16 + 1;
        let chevron_w = if fold.is_some() { 2 } else { 0 };
        let tw = (ctx.x + w - 2).saturating_sub(tx + chevron_w);
        let title_inl: Vec<Inline> = match title {
            Some(t) => t.to_vec(),
            None => vec![Inline::Text(self.words.kind(kind).to_string())],
        };
        let words = text::truncate(&plain_in(&title_inl, glyphs.chevron), tw as usize, glyphs.ellipsis);
        let title_st = TextRole::Label.style(look).fg(t(ink));
        c.put(row, tx, words.clone(), title_st);
        if let Some(open) = open {
            let cx = ctx.x + w - 3;
            c.put(
                row,
                cx,
                if open { glyphs.chevron_down } else { glyphs.chevron },
                Style::new().fg(t(ink)),
            );
            c.stops.push(Stop {
                act: Act::Fold(index, !open),
                spans: vec![(row, tx, cx + 1 - tx)],
                control: true,
            });
        }
        if open != Some(false) && !blocks.is_empty() {
            let inner = Ctx {
                x: tx,
                w: (ctx.x + w - 2).saturating_sub(tx),
                prose_w: (ctx.x + w - 2).saturating_sub(tx),
                ink: ctx.ink,
                role: TextRole::Body,
                in_table: false,
                in_link: false,
            };
            self.blocks(c, state, blocks, inner, inner);
        }
        c.decos.truncate(c.decos.len() - 3);
        let bot = c.row();
        c.put(
            bot,
            ctx.x,
            format!("{}{}{}", b.bottom_start, b.across.repeat(w as usize - 2), b.bottom_end),
            est,
        );
    }

    /// A fence: a box with its language and its copy, its code highlighted and cut at the edge.
    fn fence(&self, c: &mut Canvas, state: &MarkdownState, lang: Option<&str>, code: &str, ctx: Ctx, copy: bool) {
        let look = self.look;
        let t = |x| look.terminal(x);
        let glyphs = self.glyphs();
        let w = ctx.w.max(8);
        let edge = look.color("border");
        let b = look.box_glyphs("radius-surface");
        let est = Style::new().fg(t(edge));
        let index = c.codes;
        if copy {
            c.codes += 1;
        }
        let top = c.row();
        c.put(
            top,
            ctx.x,
            format!("{}{}{}", b.top_start, b.across.repeat(w as usize - 2), b.top_end),
            est,
        );
        let quiet = Style::new().fg(t(look.color("muted-foreground")));
        if let Some(l) = lang {
            let l = text::truncate(l, (w / 2) as usize, glyphs.ellipsis);
            c.put(top, ctx.x + 2, format!(" {l} "), quiet);
        }
        if copy && self.live {
            let words = if state.copied == Some(index) {
                &self.words.copied
            } else {
                &self.words.copy
            };
            let cw = text::width(words) as u16;
            let cx = (ctx.x + w).saturating_sub(cw + 3);
            c.put(top, cx - 1, format!(" {words} "), quiet);
            c.stops.push(Stop {
                act: Act::Copy(index, code.to_string()),
                spans: vec![(top, cx, cw)],
                control: true,
            });
        }
        c.decos.push(Deco::Glyph(ctx.x, b.down, est));
        c.decos.push(Deco::Glyph(ctx.x + w - 1, b.down, est));
        let room = w.saturating_sub(4) as usize;
        for line in code.split('\n') {
            let r = c.row();
            let mut x = ctx.x + 2;
            let pieces: Vec<(String, &str)> = highlight(lang.unwrap_or(""), line)
                .into_iter()
                .map(|(p, ink)| (p.replace('\t', "    "), ink))
                .collect();
            // A line wider than the box is cut at its edge, the ellipsis in the last column.
            let total: usize = pieces.iter().map(|(p, _)| text::width(p)).sum();
            let cut = total > room;
            let limit = if cut {
                room.saturating_sub(text::width(glyphs.ellipsis))
            } else {
                room
            };
            let mut used = 0usize;
            for (piece, ink) in pieces {
                if used >= limit {
                    break;
                }
                let mut s = String::new();
                for ch in piece.chars() {
                    let cw = text::char_width(ch);
                    if used + cw > limit {
                        break;
                    }
                    s.push(ch);
                    used += cw;
                }
                let sw = text::width(&s);
                let color = look.color(if look.has_color(ink) { ink } else { "foreground" });
                c.put(r, x, s, Style::new().fg(t(color)));
                x += sw as u16;
            }
            if cut {
                c.put(
                    r,
                    x,
                    glyphs.ellipsis,
                    Style::new().fg(t(look.color("muted-foreground"))),
                );
            }
        }
        c.decos.truncate(c.decos.len() - 2);
        let bot = c.row();
        c.put(
            bot,
            ctx.x,
            format!("{}{}{}", b.bottom_start, b.across.repeat(w as usize - 2), b.bottom_end),
            est,
        );
    }

    fn table(&self, c: &mut Canvas, head: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>], ctx: Ctx) {
        let look = self.look;
        let t = |x| look.terminal(x);
        let n = head.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
        if n == 0 {
            return;
        }
        let show_head = head.iter().any(|h| !plain(h).trim().is_empty());
        let natural = |cells: &[Vec<Inline>], k: usize| cells.get(k).map_or(0, |c| text::width(&plain(c)) as u16);
        let mut widths: Vec<u16> = (0..n)
            .map(|k| {
                let h = if show_head { natural(head, k) } else { 0 };
                rows.iter().map(|r| natural(r, k)).max().unwrap_or(0).max(h).max(1)
            })
            .collect();
        // The table's room: its columns, a column of padding each side of each, the edges.
        let frame = 3 * n as u16 + 1;
        let room = ctx.w.saturating_sub(frame).max(n as u16);
        let total: u16 = widths.iter().sum();
        if total > room {
            let mut left = room;
            for (k, w) in widths.iter_mut().enumerate() {
                let share = ((*w as u32 * room as u32) / total.max(1) as u32) as u16;
                *w = share.max(3).min(left.saturating_sub(3 * (n - k - 1) as u16)).max(1);
                left = left.saturating_sub(*w);
            }
        }
        let table_w: u16 = widths.iter().sum::<u16>() + frame;
        let x0 = if self.measure && self.measure_align == MeasureAlign::Center {
            ctx.x + ctx.w.saturating_sub(table_w) / 2
        } else {
            ctx.x
        };
        let edge = self.paint("base.rest.tableCell", "edge", "border");
        let head_ground = self.paint("base.rest.tableHead", "ground", "muted");
        let down = look.box_glyphs("radius-surface").down;
        let draw_row = |c: &mut Canvas, cells: &[Vec<Inline>], is_head: bool| {
            // Each cell's lines.
            let mut laid: Vec<Vec<Vec<Run>>> = Vec::new();
            for (k, w) in widths.iter().enumerate() {
                let cell = cells.get(k).cloned().unwrap_or_default();
                let cctx = Ctx {
                    x: 0,
                    w: *w,
                    ink: if is_head { look.color("table-head-ink") } else { ctx.ink },
                    role: if is_head { TextRole::ColumnHead } else { TextRole::Body },
                    in_table: true,
                    in_link: false,
                    prose_w: *w,
                };
                let mut runs = Vec::new();
                let cell = if is_head {
                    vec![Inline::Text(
                        TextRole::ColumnHead.transform(look, &plain_in(&cell, look.glyphs().chevron)),
                    )]
                } else {
                    cell
                };
                self.runs(c, &cell, cctx, Style::new(), &mut runs);
                laid.push(wrap_runs(&runs, *w as usize));
            }
            let h = laid.iter().map(Vec::len).max().unwrap_or(1).max(1);
            for line in 0..h {
                let r = c.row();
                if is_head {
                    c.fill(r, x0, table_w, head_ground);
                }
                let mut x = x0;
                c.put(r, x, down, Style::new().fg(t(edge)));
                for (k, w) in widths.iter().enumerate() {
                    let mut cx = x + 2;
                    if let Some(l) = laid[k].get(line) {
                        for (s, st, stop) in l {
                            let sw = text::width(s) as u16;
                            c.put(r, cx, s.clone(), *st);
                            if let Some(i) = stop {
                                c.stops[*i].spans.push((r, cx, sw));
                            }
                            cx += sw;
                        }
                    }
                    x += w + 3;
                    c.put(r, x, down, Style::new().fg(t(edge)));
                }
            }
        };
        if show_head {
            draw_row(c, head, true);
        }
        for r in rows {
            draw_row(c, r, false);
        }
    }

    /// A run of inlines flowed into the rows of its room.
    fn flow(&self, c: &mut Canvas, _state: &MarkdownState, inlines: &[Inline], ctx: Ctx) {
        let base = ctx.role.style(self.look).fg(self.look.terminal(ctx.ink));
        let mut runs = Vec::new();
        self.runs(c, inlines, ctx, base, &mut runs);
        for line in wrap_runs(&runs, ctx.w.max(1) as usize) {
            let r = c.row();
            let mut x = ctx.x;
            for (s, st, stop) in line {
                let sw = text::width(&s) as u16;
                if let Some(k) = stop {
                    c.stops[k].spans.push((r, x, sw));
                }
                c.put(r, x, s, st);
                x += sw;
            }
        }
    }

    /// Inlines as runs of styled words, each link a stop.
    fn runs(&self, c: &mut Canvas, inlines: &[Inline], ctx: Ctx, base: Style, out: &mut Vec<Run>) {
        if self.allow_html && html::has_html(inlines) {
            let read = html::inlines(inlines, self.glyphs());
            return self.runs(c, &read, ctx, base, out);
        }
        let look = self.look;
        let t = |x| look.terminal(x);
        let base = if base == Style::new() {
            ctx.role.style(look).fg(t(ctx.ink))
        } else {
            base
        };
        for i in inlines {
            match i {
                Inline::Text(s) if !ctx.in_link && !self.mentions.is_empty() => self.mention_runs(c, s, base, out),
                Inline::Text(s) => self.text_runs(s, base, None, out),
                Inline::SoftBreak => out.push((" ".into(), base, None)),
                Inline::Break => out.push(("\n".into(), base, None)),
                Inline::Emphasis(ch) => self.runs(c, ch, ctx, base.add_modifier(Modifier::ITALIC), out),
                Inline::Strong(ch) => self.runs(c, ch, ctx, base.add_modifier(Modifier::BOLD), out),
                Inline::Delete(ch) => self.runs(c, ch, ctx, base.add_modifier(Modifier::CROSSED_OUT), out),
                Inline::Highlight(ch) => {
                    let g = self.paint("base.rest.mark", "ground", "muted");
                    self.runs(c, ch, ctx, base.bg(t(g)), out);
                }
                Inline::Code(code) => {
                    let ground = match (self.inline_code, ctx.in_table) {
                        (InlineCode::Plain, _) | (InlineCode::Wash, true) => None,
                        _ => Some(self.paint("base.rest.inlineCode", "ground", "muted")),
                    };
                    let mut st = base;
                    if let Some(g) = ground {
                        st = st.bg(t(g));
                    }
                    // Code stays on one line in a table; elsewhere it wraps between its words.
                    if ctx.in_table {
                        out.push((code.replace(' ', "\u{a0}"), st, None));
                    } else {
                        out.push((code.clone(), st, None));
                    }
                }
                Inline::Math(m) => {
                    let s = if self.math { m.clone() } else { format!("${m}$") };
                    out.push((s, base.add_modifier(Modifier::ITALIC), None));
                }
                Inline::Link { url, children } => {
                    if self.allowed(url) {
                        let k = c.stops.len();
                        c.stops.push(Stop {
                            act: Act::Link(url.clone()),
                            spans: Vec::new(),
                            control: false,
                        });
                        let st = base
                            .fg(t(self.paint("base.rest.link", "ink", "primary-ink")))
                            .add_modifier(Modifier::UNDERLINED);
                        let mut inner = Vec::new();
                        self.runs(c, children, Ctx { in_link: true, ..ctx }, st, &mut inner);
                        out.extend(inner.into_iter().map(|(s, st, _)| (s, st, Some(k))));
                    } else {
                        self.runs(c, children, Ctx { in_link: true, ..ctx }, base, out);
                    }
                }
                Inline::Image { url, alt } => {
                    let quiet = base.fg(t(look.color("muted-foreground")));
                    let s = if alt.is_empty() {
                        url.clone()
                    } else {
                        format!("{alt} ({url})")
                    };
                    self.text_runs(&s, quiet, None, out);
                }
                Inline::WikiLink { target, heading, label } => {
                    let words = self.link_words(target, heading.as_deref(), label.as_deref());
                    if self.live {
                        let k = c.stops.len();
                        c.stops.push(Stop {
                            act: Act::Open(target.clone(), heading.clone()),
                            spans: Vec::new(),
                            control: false,
                        });
                        let ink = if self.missing.contains(target) {
                            look.color("muted-foreground")
                        } else {
                            self.paint("base.rest.link", "ink", "primary-ink")
                        };
                        self.text_runs(&words, base.fg(t(ink)).add_modifier(Modifier::UNDERLINED), Some(k), out);
                    } else {
                        self.text_runs(&words, base, None, out);
                    }
                }
                Inline::Embed { kind, target, heading } => match kind {
                    EmbedKind::Image { alt, .. } => {
                        let quiet = base.fg(t(look.color("muted-foreground")));
                        self.text_runs(&format!("{alt} ({target})"), quiet, None, out);
                    }
                    _ => self.runs(
                        c,
                        &[Inline::WikiLink {
                            target: target.clone(),
                            heading: heading.clone(),
                            label: None,
                        }],
                        ctx,
                        base,
                        out,
                    ),
                },
                Inline::Tag(tag) => {
                    let ink = self.paint("base.rest.link", "ink", "primary-ink");
                    let st = base.fg(t(ink)).bg(t(self.paint("base.rest.tag", "ground", "muted")));
                    let stop = self.live.then(|| {
                        c.stops.push(Stop {
                            act: Act::Tag(tag.clone()),
                            spans: Vec::new(),
                            control: false,
                        });
                        c.stops.len() - 1
                    });
                    out.push((format!("#{tag}"), st, stop));
                }
                Inline::FootnoteRef(label) => {
                    let n = match c.notes.iter().position(|l| l == label) {
                        Some(n) => n + 1,
                        None => {
                            c.notes.push(label.clone());
                            c.notes.len()
                        }
                    };
                    let st = base.fg(t(self.paint("base.rest.link", "ink", "primary-ink")));
                    out.push((format!("[{n}]"), st, None));
                }
                Inline::Html(h) => self.text_runs(h, base, None, out),
                Inline::Part(_) => {}
            }
        }
    }

    /// Words with the mentions of the people given drawn as chips, the rest as words.
    fn mention_runs(&self, c: &mut Canvas, s: &str, base: Style, out: &mut Vec<Run>) {
        let look = self.look;
        let t = |x| look.terminal(x);
        let mut at = 0;
        for (start, end, person) in find_mentions(s, &self.mentions) {
            if start > at {
                self.text_runs(&s[at..start], base, None, out);
            }
            let me = self.me.as_deref() == Some(person.id.as_str());
            let (ground, ink) = if me {
                (
                    self.paint("base.rest.mentionMe", "ground", "muted"),
                    self.paint("base.rest.mentionMe", "ink", "foreground"),
                )
            } else {
                (
                    self.paint("base.rest.mention", "ground", "muted"),
                    self.paint("base.rest.mention", "ink", "primary-ink"),
                )
            };
            let mut st = base.fg(t(ink)).bg(t(ground));
            // Sixteen colors (T1): `primary/12` is a faint wash at rest and takes the terminal's
            // ground (`colorDepth.ansi16.faintWash`), and `primary-ink` on it is read against a
            // light theme's background, where it falls under 3:1 and takes the terminal's ink
            // (`legibility`): the chip would be body text. It takes its ink's index as its ground,
            // and [`Look::finish`] draws its words in whichever of the terminal's two colors reads
            // on that index (an ink on a wash of its own color), so it is a chip in either scheme.
            if !me
                && look.depth() == Depth::Ansi16
                && let Some(i @ Color::Indexed(_)) = st.fg
            {
                st = st.bg(i);
            }
            let stop = (self.live && self.open_mentions).then(|| {
                c.stops.push(Stop {
                    act: Act::Mention(person.id.clone(), person.name.clone()),
                    spans: Vec::new(),
                    control: false,
                });
                c.stops.len() - 1
            });
            // Padded a column each side, the chip kept whole on its line.
            out.push((format!("\u{a0}{}\u{a0}", &s[start..end]), st, stop));
            at = end;
        }
        if at < s.len() {
            self.text_runs(&s[at..], base, None, out);
        }
    }

    /// Words, with a search's matches marked.
    fn text_runs(&self, s: &str, st: Style, stop: Option<usize>, out: &mut Vec<Run>) {
        let Some(h) = &self.highlight else {
            out.push((s.to_string(), st, stop));
            return;
        };
        let look = self.look;
        let mark = st
            .bg(look.terminal(self.paint("base.rest.searchMark", "ground", "muted")))
            .fg(look.terminal(self.paint("base.rest.searchMark", "ink", "primary-ink")));
        let lower = s.to_lowercase();
        let needle = h.to_lowercase();
        // Lowercasing may change a string's length; mark only where it does not.
        if lower.len() != s.len() {
            out.push((s.to_string(), st, stop));
            return;
        }
        let mut at = 0;
        while let Some(k) = lower[at..].find(&needle) {
            let k = at + k;
            if k > at {
                out.push((s[at..k].to_string(), st, stop));
            }
            out.push((s[k..k + needle.len()].to_string(), mark, stop));
            at = k + needle.len();
        }
        if at < s.len() {
            out.push((s[at..].to_string(), st, stop));
        }
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, state: &MarkdownState, width: u16) -> u16 {
        self.lay(state, width).lines.len() as u16
    }

    /// Where the app's parts and embeds land in the view drawn last, those in view.
    pub fn slots(&self, state: &MarkdownState) -> Vec<(Slot, Rect)> {
        let area = state.area;
        let c = self.lay(state, area.width);
        c.slots
            .into_iter()
            .filter_map(|(slot, row, x, w, h)| {
                let r = Rect::new(area.x + x, area.y + row as u16, w, h);
                let shown = Rect::new(area.x, area.y + state.top, area.width, area.height);
                let vis = r.intersection(shown);
                (!vis.is_empty()).then(|| (slot, Rect::new(vis.x, vis.y - state.top, vis.width, vis.height)))
            })
            .collect()
    }

    /// How many stops the text has.
    pub fn stop_count(&self, state: &MarkdownState) -> usize {
        self.lay(state, state.area.width.max(1)).stops.len()
    }

    /// What the status line says while a stop has focus: a link's address, a note's name.
    pub fn tip(&self, state: &MarkdownState) -> Option<String> {
        let c = self.lay(state, state.area.width.max(1));
        let s = c.stops.get(state.focus?)?;
        Some(match &s.act {
            Act::Link(url) => url.clone(),
            Act::Open(t, h) => wiki_words(t, h.as_deref(), None, self.glyphs().chevron),
            Act::Tag(t) => format!("#{t}"),
            Act::Mention(_, name) => name.clone(),
            Act::Copy(..) => self.words.copy.clone(),
            Act::Fold(..) => return None,
        })
    }

    fn act(&self, state: &mut MarkdownState, act: &Act) -> MarkdownEvent {
        match act {
            Act::Link(url) => MarkdownEvent::Link(url.clone()),
            Act::Open(t, h) => MarkdownEvent::Open {
                target: t.clone(),
                heading: h.clone(),
            },
            Act::Tag(t) => MarkdownEvent::Tag(t.clone()),
            Act::Mention(id, _) => MarkdownEvent::Mention(id.clone()),
            Act::Copy(i, code) => {
                state.copied = Some(*i);
                MarkdownEvent::Copy(code.clone())
            }
            Act::Fold(i, open) => {
                state.folds.insert(*i, *open);
                MarkdownEvent::Fold(*i, *open)
            }
        }
    }

    fn reveal(&self, state: &mut MarkdownState, c: &Canvas) {
        let Some(s) = state.focus.and_then(|f| c.stops.get(f)) else {
            return;
        };
        let Some(&(row, _, _)) = s.spans.first() else {
            return;
        };
        let (row, h) = (row as u16, state.area.height.max(1));
        if row < state.top {
            state.top = row;
        } else if row >= state.top + h {
            state.top = row + 1 - h;
        }
    }

    /// A key while the view has focus. Tab and Shift+Tab move through the links, the copies and
    /// the folding titles and pass on at the ends (Ignored); Enter follows the link, copies or
    /// folds; Space folds a folding title. Up, Down, PageUp, PageDown, Home and End scroll.
    pub fn handle(&self, state: &mut MarkdownState, key: KeyPress) -> MarkdownEvent {
        if key.ctrl || key.alt {
            return MarkdownEvent::Ignored;
        }
        let c = self.lay(state, state.area.width.max(1));
        let n = c.stops.len();
        let at = state.focus.filter(|&f| f < n);
        let go = |state: &mut MarkdownState, to: usize| {
            state.focus = Some(to);
            state.keyboard = true;
            self.reveal(state, &c);
            MarkdownEvent::Moved
        };
        let h = state.area.height.max(1);
        let end = (c.lines.len() as u16).saturating_sub(h);
        let scroll = |state: &mut MarkdownState, top: u16| {
            state.top = top.min(end);
            MarkdownEvent::Moved
        };
        match key.key {
            Key::Tab if n > 0 => match at {
                None => {
                    let from = self.reached_rows(&c, state).map_or(0, |(a, _)| a);
                    let k = c
                        .stops
                        .iter()
                        .position(|s| s.spans.first().is_some_and(|&(r, _, _)| r >= from));
                    go(state, k.unwrap_or(0))
                }
                Some(a) if a + 1 < n => go(state, a + 1),
                _ => MarkdownEvent::Ignored,
            },
            Key::BackTab if n > 0 => match at {
                None => go(state, n - 1),
                Some(a) if a > 0 => go(state, a - 1),
                _ => MarkdownEvent::Ignored,
            },
            Key::Enter => match at {
                Some(a) => self.act(state, &c.stops[a].act),
                None => MarkdownEvent::Ignored,
            },
            Key::Char(' ') => match at.map(|a| &c.stops[a].act) {
                Some(act @ Act::Fold(..)) => self.act(state, act),
                _ => scroll(state, state.top + h.saturating_sub(1).max(1)),
            },
            Key::Down => scroll(state, state.top + 1),
            Key::Up => scroll(state, state.top.saturating_sub(1)),
            Key::PageDown => scroll(state, state.top + h.saturating_sub(1).max(1)),
            Key::PageUp => scroll(state, state.top.saturating_sub(h.saturating_sub(1).max(1))),
            Key::Home => scroll(state, 0),
            Key::End => scroll(state, end),
            _ => MarkdownEvent::Ignored,
        }
    }

    /// The stop drawn at `at`, by its place.
    pub fn stop_at(&self, state: &MarkdownState, at: Position) -> Option<usize> {
        if !state.area.contains(at) {
            return None;
        }
        let c = self.lay(state, state.area.width);
        let (row, x) = ((at.y - state.area.y + state.top) as usize, at.x - state.area.x);
        c.stops
            .iter()
            .position(|s| s.spans.iter().any(|&(r, sx, w)| r == row && x >= sx && x < sx + w))
    }

    /// A pointer event where it was last drawn: a press on a stop acts on it (focus going to it
    /// without the ring), and the wheel scrolls.
    pub fn pointer(&self, state: &mut MarkdownState, p: Pointer) -> MarkdownEvent {
        match p.kind {
            PointerKind::Press => {
                let Some(k) = self.stop_at(state, p.at) else {
                    return MarkdownEvent::Ignored;
                };
                let c = self.lay(state, state.area.width);
                state.focus = Some(k);
                state.keyboard = false;
                self.act(state, &c.stops[k].act)
            }
            PointerKind::ScrollDown | PointerKind::ScrollUp if state.area.contains(p.at) => {
                let rows = self.height(state, state.area.width);
                let end = rows.saturating_sub(state.area.height);
                state.top = if p.kind == PointerKind::ScrollDown {
                    (state.top + 3).min(end)
                } else {
                    state.top.saturating_sub(3)
                };
                MarkdownEvent::Moved
            }
            _ => MarkdownEvent::Ignored,
        }
    }
}

/// A block's sentence, for the inline view.
fn inline_of(b: &Block) -> Vec<Inline> {
    match b {
        Block::Paragraph(i) | Block::Heading { inlines: i, .. } => i.clone(),
        Block::Quote(bs) | Block::Callout { blocks: bs, .. } => bs.iter().flat_map(inline_of).collect(),
        Block::List { items, .. } => items
            .iter()
            .flat_map(|it| it.blocks.iter().flat_map(inline_of))
            .collect(),
        _ => Vec::new(),
    }
}

/// The parts a sentence marks, in order.
fn parts_in(inlines: &[Inline], out: &mut Vec<String>) {
    for i in inlines {
        match i {
            Inline::Part(id) => out.push(id.clone()),
            Inline::Emphasis(k) | Inline::Strong(k) | Inline::Delete(k) | Inline::Highlight(k) => parts_in(k, out),
            Inline::Link { children, .. } => parts_in(children, out),
            _ => {}
        }
    }
}

/// Runs wrapped into lines of at most `max` cells, broken at spaces; a word longer than a line is
/// broken where it reaches the end. A `\n` run breaks the line.
fn wrap_runs(runs: &[Run], max: usize) -> Vec<Vec<Run>> {
    // Words: pieces of runs between spaces, each with the space before it (its style).
    struct Word {
        pieces: Vec<Run>,
        space: Option<Run>,
        hard: bool,
    }
    let mut words: Vec<Word> = Vec::new();
    let mut cur: Vec<Run> = Vec::new();
    let mut space: Option<Run> = None;
    let mut pending_space: Option<Run> = None;
    for (s, st, stop) in runs {
        if s == "\n" {
            words.push(Word {
                pieces: std::mem::take(&mut cur),
                space: space.take(),
                hard: true,
            });
            pending_space = None;
            continue;
        }
        let mut piece = String::new();
        for ch in s.chars() {
            if ch == ' ' || ch == '\n' {
                if !piece.is_empty() {
                    cur.push((std::mem::take(&mut piece), *st, *stop));
                }
                if !cur.is_empty() {
                    words.push(Word {
                        pieces: std::mem::take(&mut cur),
                        space: space.take(),
                        hard: false,
                    });
                }
                pending_space = Some((" ".into(), *st, *stop));
                continue;
            }
            if cur.is_empty() && piece.is_empty() {
                space = pending_space.take();
            }
            piece.push(if ch == '\u{a0}' { ' ' } else { ch });
        }
        if !piece.is_empty() {
            cur.push((piece, *st, *stop));
        }
    }
    if !cur.is_empty() {
        words.push(Word {
            pieces: cur,
            space,
            hard: false,
        });
    }
    let max = max.max(1);
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    let mut used = 0usize;
    for w in words {
        let ww: usize = w.pieces.iter().map(|(s, _, _)| text::width(s)).sum();
        let sep = usize::from(used > 0 && w.space.is_some());
        if used > 0 && used + sep + ww > max {
            lines.push(Vec::new());
            used = 0;
        }
        let line = lines.last_mut().expect("a line");
        if used > 0
            && let Some(sp) = &w.space
        {
            // A space between two parts of one stop keeps the stop's look; else plain.
            let joins = sp.2.is_some() && w.pieces.first().is_some_and(|p| p.2 == sp.2);
            if joins {
                line.push((" ".into(), sp.1, sp.2));
            } else {
                line.push((" ".into(), strip_ground(sp.1), None));
            }
            used += 1;
        }
        for (s, st, stop) in w.pieces {
            let mut s = s;
            loop {
                let sw = text::width(&s);
                if used + sw <= max {
                    used += sw;
                    lines.last_mut().expect("a line").push((s, st, stop));
                    break;
                }
                // Longer than the line: as much as fits, the rest on the next.
                let room = max - used;
                let mut head = String::new();
                let mut hw = 0;
                let mut rest = s.chars();
                for ch in rest.by_ref() {
                    let cw = text::char_width(ch);
                    if hw + cw > room {
                        let mut r = String::from(ch);
                        r.extend(rest.by_ref());
                        s = r;
                        break;
                    }
                    head.push(ch);
                    hw += cw;
                }
                if !head.is_empty() {
                    lines.last_mut().expect("a line").push((head, st, stop));
                }
                lines.push(Vec::new());
                used = 0;
                if s.is_empty() {
                    break;
                }
            }
        }
        if w.hard {
            lines.push(Vec::new());
            used = 0;
        }
    }
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// A space's style without the ground of the run it stood in (a chip's, a mark's), so a ground
/// never runs on between words that are not one piece.
fn strip_ground(st: Style) -> Style {
    let mut s = st;
    s.bg = None;
    s.sub_modifier = Modifier::empty();
    s.remove_modifier(Modifier::UNDERLINED | Modifier::CROSSED_OUT)
}

/// A line of code as pieces in their `code-*` colors: comments, strings, numbers, and the
/// language's keywords; the rest in `foreground`.
fn highlight(lang: &str, line: &str) -> Vec<(String, &'static str)> {
    let lang = lang.to_lowercase();
    let comment: &[&str] = match lang.as_str() {
        "bash" | "sh" | "shell" | "python" | "py" | "yaml" | "yml" | "toml" | "ruby" => &["#"],
        "sql" => &["--"],
        "json" | "ansi" | "markdown" | "md" | "math" | "mermaid" | "" => &[],
        _ => &["//"],
    };
    let keywords: &[&str] = match lang.as_str() {
        "rust" | "rs" => &[
            "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "match", "if", "else", "for", "while",
            "loop", "return", "self", "Self", "const", "static", "trait", "where", "as", "in", "move", "async",
            "await",
        ],
        "python" | "py" => &[
            "def", "class", "import", "from", "return", "if", "elif", "else", "for", "while", "in", "not", "and", "or",
            "with", "as", "try", "except", "None", "True", "False", "lambda", "yield", "pass",
        ],
        "javascript" | "js" | "typescript" | "ts" | "tsx" | "jsx" => &[
            "const",
            "let",
            "var",
            "function",
            "return",
            "if",
            "else",
            "for",
            "while",
            "import",
            "export",
            "from",
            "class",
            "new",
            "async",
            "await",
            "type",
            "interface",
            "true",
            "false",
            "null",
            "undefined",
        ],
        "bash" | "sh" | "shell" => &[
            "if", "then", "else", "fi", "for", "do", "done", "case", "esac", "export", "echo",
        ],
        "sql" => &[
            "select", "from", "where", "and", "or", "insert", "into", "update", "delete", "join", "on", "group", "by",
            "order", "limit", "as", "SELECT", "FROM", "WHERE", "AND", "OR", "JOIN", "ON", "GROUP", "BY", "ORDER",
            "LIMIT", "AS",
        ],
        "json" | "yaml" | "yml" => &["true", "false", "null"],
        _ => &[],
    };
    let mut out: Vec<(String, &'static str)> = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut plain = String::new();
    let flush = |plain: &mut String, out: &mut Vec<(String, &'static str)>| {
        if !plain.is_empty() {
            out.push((std::mem::take(plain), "foreground"));
        }
    };
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        if comment.iter().any(|c| rest.starts_with(*c)) {
            flush(&mut plain, &mut out);
            out.push((rest, "code-comment"));
            break;
        }
        let ch = chars[i];
        if (ch == '"' || ch == '\'' || ch == '`') && !lang.is_empty() && lang != "markdown" && lang != "md" {
            flush(&mut plain, &mut out);
            let mut j = i + 1;
            while j < chars.len() && chars[j] != ch {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(chars.len());
            out.push((chars[i..end].iter().collect(), "code-string"));
            i = end;
            continue;
        }
        if ch.is_ascii_digit() && (i == 0 || !chars[i - 1].is_alphanumeric()) && !lang.is_empty() {
            flush(&mut plain, &mut out);
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_') {
                j += 1;
            }
            out.push((chars[i..j].iter().collect(), "code-number"));
            i = j;
            continue;
        }
        if (ch.is_alphabetic() || ch == '_') && (i == 0 || !"-/.:".contains(chars[i - 1])) {
            let mut j = i;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            if keywords.contains(&word.as_str()) {
                flush(&mut plain, &mut out);
                out.push((word, "code-keyword"));
            } else {
                plain += &word;
            }
            i = j;
            continue;
        }
        plain.push(ch);
        i += 1;
    }
    flush(&mut plain, &mut out);
    out
}

/// How long the block a line reached stays marked (the spec's 2 seconds).
const REACHED_MS: u64 = 2000;

impl StatefulWidget for &MarkdownView<'_> {
    type State = MarkdownState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MarkdownState) {
        let area = area.intersection(buf.area);
        state.area = area;
        if area.width < 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let opened = self.open_line(state);
        let c = self.lay(state, area.width);
        let end = (c.lines.len() as u16).saturating_sub(area.height);
        let reached = self.reached_rows(&c, state);
        if let (true, Some((a, _))) = (opened, reached) {
            state.top = a as u16;
        }
        state.top = state.top.min(end);
        let bare = look.depth() == Depth::None;
        // The block a line reached, on `reached` for 2 seconds after it was opened.
        let marked = match (&state.reached, self.line, reached) {
            (Some((_, at)), Some((_, now)), Some(rows)) if now.saturating_sub(*at) < REACHED_MS => Some(rows),
            _ => None,
        };
        if let Some((a, b)) = marked {
            let ground = self.paint("base.rest.reached", "ground", "warning");
            for i in a.max(state.top as usize)..b {
                let y = area.y + (i as u16 - state.top);
                if y >= area.bottom() {
                    break;
                }
                buf.set_style(
                    Rect::new(area.x, y, area.width, 1),
                    Style::new().bg(look.terminal(ground)),
                );
            }
        }
        for (i, line) in c.lines.iter().enumerate().skip(state.top as usize) {
            let y = area.y + (i as u16 - state.top);
            if y >= area.bottom() {
                break;
            }
            for &(x, w, color) in &line.fills {
                let r = Rect::new(area.x + x, y, w, 1).intersection(area);
                buf.set_style(r, Style::new().bg(look.terminal(color)));
            }
            for (x, s, st) in &line.spans {
                let x = area.x + x;
                if x < area.right() {
                    buf.set_stringn(x, y, s, (area.right() - x) as usize, *st);
                }
            }
        }
        // Keyboard focus: a link in reverse video, a control's ring beside it.
        let Some(stop) = state.focus.filter(|_| state.keyboard).and_then(|f| c.stops.get(f)) else {
            return;
        };
        let ring = look.color("ring");
        let glyphs = look.glyphs();
        let mention_chip = matches!(&stop.act, Act::Mention(id, _) if self.me.as_deref() != Some(id.as_str()));
        let mention_me = matches!(&stop.act, Act::Mention(id, _) if self.me.as_deref() == Some(id.as_str()));
        for &(row, x, w) in &stop.spans {
            let Some(y) = (row as u16).checked_sub(state.top).map(|d| area.y + d) else {
                continue;
            };
            if y >= area.bottom() {
                continue;
            }
            let r = Rect::new(area.x + x, y, w, 1).intersection(area);
            if mention_chip && look.depth() == Depth::Ansi16 {
                // A chip on its ink's index, reversed, is the same index on itself: in sixteen
                // colors a focused mention is reverse video on the terminal's own two colors.
                buf.set_style(
                    r,
                    Style::new()
                        .fg(Color::Reset)
                        .bg(Color::Reset)
                        .add_modifier(Modifier::REVERSED),
                );
            } else if mention_me && look.depth() == Depth::Ansi16 && r.width >= 3 {
                // The reader's own is reverse video at rest in sixteen colors (`faintWash`), so
                // reverse video cannot tell its focus: as a chip's focus, the ring in its padding
                // columns at each end, on the terminal's own ground, the words still reversed.
                for (x, glyph) in [(r.x, glyphs.ring_start), (r.right() - 1, glyphs.ring_end)] {
                    let cell = &mut buf[(x, y)];
                    cell.set_symbol(glyph).set_fg(look.terminal(ring)).set_bg(Color::Reset);
                    cell.modifier.remove(Modifier::REVERSED);
                }
            } else if !stop.control || bare {
                buf.set_style(r, Style::new().add_modifier(Modifier::REVERSED));
            } else {
                if r.x > area.x {
                    buf[(r.x - 1, y)]
                        .set_symbol(glyphs.ring_start)
                        .set_fg(look.terminal(ring));
                }
                if r.right() < area.right() {
                    buf[(r.right(), y)]
                        .set_symbol(glyphs.ring_end)
                        .set_fg(look.terminal(ring));
                }
            }
        }
    }
}
