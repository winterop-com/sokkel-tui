//! The code editor's completion list and its hover tooltip, drawn as layers over the page
//! ([`CodeEditor::render_popups`](super::CodeEditor::render_popups)).
//!
//! The list (`completion`) is a box in `tooltip`'s ground and edge under the word being completed
//! (over it where there is no room below), a row a word: the label in `completion`'s ink, its
//! detail a column after it in `muted-foreground`, the chosen row on `completion`'s `selected`
//! ground in its ink; at most eight rows, scrolled to keep the chosen one in view. The tooltip
//! (`tooltip`) is a box over the word it is about, at most 56 columns (the web's 28rem): a
//! problem's message with its start edge in its tone, or a hover's detail in `muted-foreground`
//! over its words (proposal c90).

use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Borders, Clear, Widget};

/// What a completion is, for the list (`kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Function,
    Keyword,
    Variable,
    Property,
    Constant,
    Type,
    Enum,
    Text,
}

/// A word offered while typing (`CodeCompletion`): its label, a few words beside it, what it does
/// (said in the status line while it is chosen), its kind, and the text put in when it is not the
/// label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    pub detail: Option<String>,
    pub docs: Option<String>,
    pub kind: Option<CompletionKind>,
    pub apply: Option<String>,
}

impl Completion {
    pub fn new(label: impl Into<String>) -> Completion {
        Completion {
            label: label.into(),
            detail: None,
            docs: None,
            kind: None,
            apply: None,
        }
    }

    pub fn detail(mut self, words: impl Into<String>) -> Completion {
        self.detail = Some(words.into());
        self
    }

    pub fn docs(mut self, words: impl Into<String>) -> Completion {
        self.docs = Some(words.into());
        self
    }

    pub fn kind(mut self, kind: CompletionKind) -> Completion {
        self.kind = Some(kind);
        self
    }

    pub fn apply(mut self, text: impl Into<String>) -> Completion {
        self.apply = Some(text.into());
        self
    }
}

/// An offer as the list holds it: what it puts in, what of it to select once it is in, and the
/// snippet's fields (bytes of `insert`) a key whose object requires keys carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub label: String,
    pub detail: Option<String>,
    pub docs: Option<String>,
    pub kind: Option<CompletionKind>,
    pub insert: String,
    pub select: Option<(usize, usize)>,
    pub fields: Vec<(usize, usize)>,
    pub boost: i32,
    pub deprecated: bool,
}

impl Offer {
    pub fn new(label: &str) -> Offer {
        Offer {
            label: label.to_string(),
            detail: None,
            docs: None,
            kind: None,
            insert: label.to_string(),
            select: None,
            fields: Vec::new(),
            boost: 0,
            deprecated: false,
        }
    }

    pub fn from(c: &Completion) -> Offer {
        Offer {
            detail: c.detail.clone(),
            docs: c.docs.clone(),
            kind: c.kind,
            insert: c.apply.clone().unwrap_or_else(|| c.label.clone()),
            ..Offer::new(&c.label)
        }
    }
}

/// How well a label matches what is typed: 2 where it starts with it, 1 where its letters come in
/// order, none where they do not; case is not looked at.
fn score(label: &str, typed: &str) -> Option<i32> {
    if typed.is_empty() {
        return Some(0);
    }
    let (l, t) = (label.to_lowercase(), typed.to_lowercase());
    if l.starts_with(&t) {
        return Some(2);
    }
    let mut cs = l.chars();
    t.chars().all(|c| cs.any(|x| x == c)).then_some(1)
}

/// The offers that match what is typed, best first: by how well, then their boost, then their
/// labels, as CodeMirror sorts them.
pub(crate) fn filter(offers: &[Offer], typed: &str) -> Vec<Offer> {
    let mut kept: Vec<(i32, &Offer)> = offers
        .iter()
        .filter_map(|o| score(&o.label, typed).map(|s| (s * 100 + o.boost, o)))
        .collect();
    kept.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    kept.into_iter().map(|(_, o)| o.clone()).collect()
}

/// The most rows the list shows.
pub(crate) const LIST_ROWS: usize = 8;

/// The widest a tooltip stands, in columns (28rem).
const TIP_COLUMNS: usize = 56;

fn frame(look: &Look, area: Rect, buf: &mut Buffer, edge: Rgba, ground: Rgba) -> Rect {
    let t = |c: Rgba| look.terminal(c);
    Clear.render(area, buf);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_set(look.border_set("radius-control"))
        .border_style(Style::new().fg(t(edge)).bg(t(look.color("background"))));
    let inner = block.inner(area);
    block.render(area, buf);
    buf.set_style(inner, Style::new().bg(t(ground)));
    inner
}

/// Draw the list under (or over) the cell `at`, in `window`.
pub(crate) fn draw_list(look: &Look, window: Rect, at: (u16, u16), buf: &mut Buffer, offers: &[Offer], chosen: usize) {
    if offers.is_empty() {
        return;
    }
    let t = |c: Rgba| look.terminal(c);
    let paint = |k: &str, f: &str, token: &str| look.paint(k, f).unwrap_or_else(|| look.color(token));
    let ground = paint("code-editor.base.rest.tooltip", "ground", "popover");
    let edge = paint("code-editor.base.rest.tooltip", "edge", "border");
    let ink = paint("code-editor.base.rest.completion", "ink", "popover-foreground");
    let lit_ground = paint("code-editor.base.selected.completion", "ground", "accent");
    let lit_ink = paint("code-editor.base.selected.completion", "ink", "accent-foreground");
    let quiet = look.color("muted-foreground");
    let wide = offers
        .iter()
        .map(|o| text::width(&o.label) + o.detail.as_ref().map_or(0, |d| text::width(d) + 2))
        .max()
        .unwrap_or(0);
    let w = (wide as u16 + 4).min(window.width);
    let rows = offers.len().min(LIST_ROWS) as u16;
    let h = rows + 2;
    let x =
        at.0.saturating_sub(2)
            .max(window.x)
            .min(window.right().saturating_sub(w));
    let y = if at.1 + 1 + h <= window.bottom() {
        at.1 + 1
    } else if at.1 >= window.y + h {
        at.1 - h
    } else {
        window.bottom().saturating_sub(h)
    };
    let inner = frame(look, Rect::new(x, y, w, h), buf, edge, ground);
    let top = chosen.saturating_sub(LIST_ROWS - 1);
    for (i, o) in offers.iter().enumerate().skip(top).take(LIST_ROWS) {
        let y = inner.y + (i - top) as u16;
        let (g, k) = if i == chosen {
            (lit_ground, lit_ink)
        } else {
            (ground, ink)
        };
        let row = Rect::new(inner.x, y, inner.width, 1);
        buf.set_style(row, Style::new().bg(t(g)));
        let room = inner.width.saturating_sub(2) as usize;
        let mut st = TextRole::Body.style(look).bg(t(g)).fg(t(k));
        if i == chosen && look.depth() == crate::look::Depth::None {
            // Without color the chosen row is reverse video.
            st = st.add_modifier(ratatui::style::Modifier::REVERSED);
            buf.set_style(row, Style::new().add_modifier(ratatui::style::Modifier::REVERSED));
        }
        if o.deprecated {
            st = st.add_modifier(ratatui::style::Modifier::CROSSED_OUT);
        }
        buf.set_stringn(inner.x + 1, y, &o.label, room, st);
        if let Some(d) = &o.detail {
            let at = text::width(&o.label) + 2;
            if at < room {
                let dk = if i == chosen { k } else { quiet };
                buf.set_stringn(
                    inner.x + 1 + at as u16,
                    y,
                    d,
                    room - at,
                    TextRole::Body.style(look).bg(t(g)).fg(t(dk)),
                );
            }
        }
    }
}

/// What a tooltip says: a problem's message in its tone, or a hover's detail and words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tip {
    Problem(super::MarkTone, String),
    Hover(Option<String>, String),
}

/// Draw a tooltip over the word that starts at the cell `at`, in `window`.
pub(crate) fn draw_tip(look: &Look, window: Rect, at: (u16, u16), buf: &mut Buffer, tip: &Tip) {
    let t = |c: Rgba| look.terminal(c);
    let paint = |k: &str, f: &str, token: &str| look.paint(k, f).unwrap_or_else(|| look.color(token));
    let ground = paint("code-editor.base.rest.tooltip", "ground", "popover");
    let mut edge = paint("code-editor.base.rest.tooltip", "edge", "border");
    let ink = paint("code-editor.base.rest.tooltip", "ink", "popover-foreground");
    let quiet = look.color("muted-foreground");
    let room = (window.width as usize).saturating_sub(4).min(TIP_COLUMNS);
    let mut lines: Vec<(String, Rgba)> = Vec::new();
    let mut rule = None;
    match tip {
        Tip::Problem(tone, words) => {
            rule = look.paint(&format!("code-editor.base.{}.tooltip", tone.key()), "rule");
            lines.extend(text::wrap(words, room).into_iter().map(|l| (l, ink)));
        }
        Tip::Hover(detail, words) => {
            if let Some(d) = detail {
                lines.extend(text::wrap(d, room).into_iter().map(|l| (l, quiet)));
            }
            lines.extend(text::wrap(words, room).into_iter().map(|l| (l, ink)));
        }
    }
    if lines.is_empty() || room == 0 {
        return;
    }
    let w = lines.iter().map(|l| text::width(&l.0)).max().unwrap_or(0) as u16 + 4;
    let h = lines.len() as u16 + 2;
    let x =
        at.0.saturating_sub(2)
            .max(window.x)
            .min(window.right().saturating_sub(w));
    let y = if at.1 >= window.y + h {
        at.1 - h
    } else {
        (at.1 + 1).min(window.bottom().saturating_sub(h))
    };
    let area = Rect::new(x, y, w.min(window.width), h);
    let inner = frame(look, area, buf, edge, ground);
    // A problem's start edge in its tone (the web's 3 px start rule).
    if let Some(r) = rule {
        edge = r;
        for yy in area.y..area.bottom() {
            buf[(area.x, yy)].set_fg(t(edge));
        }
    }
    for (i, (l, k)) in lines.iter().enumerate() {
        buf.set_stringn(
            inner.x + 1,
            inner.y + i as u16,
            l,
            room,
            TextRole::Help.style(look).bg(t(ground)).fg(t(*k)),
        );
    }
}
