//! Detail pane (parts/detail-pane): one thing's detail as a side panel holds it, such as the run
//! chosen in the page beside it. Titled sections one under the other, each with an optional
//! sentence, its facts as terms beside their values, and room for the app's own content after
//! them; the thing's verbs on a line at the end. It has no ground of its own: it stands on the
//! ground it is drawn on, the side panel's (`side-panel.base.rest.panel`) or a dialog's (`popover`).
//! Taller than its room, it scrolls in the room's [`crate::Scroll`] (the side panel's content and a
//! dialog's body each scroll), measured by [`DetailPane::height`].
//!
//! In cells: a section pads two columns across (16 px) and a row above and below at regular (12
//! px; none at compact), its pieces with no row between (8 px is no row). Its heading is
//! `text.badge` upper case in `faint`; the summary `text.body`; terms `text.help` in
//! `muted-foreground` in one column (the longest term, at most 40 percent of the section), the
//! values beside them two columns on (12 px), a missing value a dash in `faint`. A rule in
//! `border` under every section but the last. The verbs follow, padded as a section is, a column
//! apart, wrapping to as many lines as they need.
//!
//! A section's actions stand at its heading row's end, one-row ghost buttons a column apart. A wide
//! fact (`wide`) puts its value under its term across the section. [`DetailPane::term_width`] holds
//! the terms' column at a width the app names (`termWidth`). A fact in the code face or in tabular
//! figures (`code`, `numeric`) is drawn as any other: a terminal has one face, its figures already
//! of one width. The colors are the contract's `detail-pane` paints: the heading's and the term's
//! ink, the section's rule.

use crate::button::Button;
use crate::cells::by_density;
use crate::look::Look;
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// One section of the pane: a title, an optional sentence, its facts, and rows the app draws.
#[derive(Debug, Clone, Default)]
pub struct PaneSection {
    pub title: String,
    pub summary: Option<String>,
    /// Terms beside their values; `None` is the quiet dash.
    pub facts: Vec<(String, Option<String>)>,
    /// Facts that are a status, by their place among the facts: drawn as a dot and its word.
    pub statuses: Vec<(usize, crate::status::Status)>,
    /// Rows left after the facts for the app's own content (a preview, a run's steps): see
    /// [`DetailLayout::content`].
    pub content_rows: u16,
    /// Small controls at the heading row's end that act on the whole section (Clear), by label.
    pub actions: Vec<String>,
    /// Facts drawn wide, by their place among the facts: the value under its term, across.
    pub wide: Vec<usize>,
}

impl PaneSection {
    /// The columns between a term and its value (12 px).
    fn gap() -> u16 {
        2
    }

    pub fn new(title: impl Into<String>) -> PaneSection {
        PaneSection {
            title: title.into(),
            ..PaneSection::default()
        }
    }

    pub fn summary(mut self, words: impl Into<String>) -> Self {
        self.summary = Some(words.into());
        self
    }

    pub fn facts<T: Into<String>, V: Into<String>>(mut self, facts: impl IntoIterator<Item = (T, Option<V>)>) -> Self {
        // Added after those given before (a status among them), in order.
        self.facts
            .extend(facts.into_iter().map(|(t, v)| (t.into(), v.map(Into::into))));
        self
    }

    /// A fact that is a status (a health check's, a run's): its dot and its word in the status's
    /// colors, as a table cell and a page header's lead say it.
    pub fn status(mut self, term: impl Into<String>, status: crate::status::Status) -> Self {
        self.statuses.push((self.facts.len(), status.clone()));
        self.facts.push((term.into(), Some(format!("  {}", status.words()))));
        self
    }

    /// A fact whose value stands under its term across the section (`wide`): a long path, a
    /// sentence.
    pub fn wide_fact(mut self, term: impl Into<String>, value: Option<impl Into<String>>) -> Self {
        self.wide.push(self.facts.len());
        self.facts.push((term.into(), value.map(Into::into)));
        self
    }

    /// Controls at the end of the heading's row that act on the whole section, by their labels.
    pub fn actions(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.actions = labels.into_iter().map(Into::into).collect();
        self
    }

    fn is_wide(&self, i: usize) -> bool {
        self.wide.contains(&i)
    }

    /// Rows after the facts for the app to draw its own content in.
    pub fn content(mut self, rows: u16) -> Self {
        self.content_rows = rows;
        self
    }
}

/// Where the pane's pieces landed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetailLayout {
    /// Each section's room for the app's own content, by section, where it has any.
    pub content: Vec<(usize, Rect)>,
    /// Each verb, by its index.
    pub actions: Vec<(usize, Rect)>,
    /// Each section's own actions, by (section, action).
    pub section_actions: Vec<((usize, usize), Rect)>,
}

/// A detail pane.
#[derive(Debug, Clone)]
pub struct DetailPane<'a> {
    look: &'a Look,
    sections: Vec<PaneSection>,
    actions: Vec<Button<'a>>,
    term_width: Option<u16>,
    focus: Option<(usize, usize)>,
}

impl<'a> DetailPane<'a> {
    pub fn new(look: &'a Look) -> DetailPane<'a> {
        DetailPane {
            look,
            sections: Vec::new(),
            actions: Vec::new(),
            term_width: None,
            focus: None,
        }
    }

    /// The terms' column at `cols` columns (`termWidth`), in place of the longest term's width
    /// (`auto`); at most the section's room less the gap.
    pub fn term_width(mut self, cols: Option<u16>) -> Self {
        self.term_width = cols;
        self
    }

    /// Keyboard focus on a section's action, by (section, action): its ring is drawn.
    pub fn focused(mut self, action: Option<(usize, usize)>) -> Self {
        self.focus = action;
        self
    }

    fn section_button(&self, s: usize, k: usize) -> Button<'a> {
        Button::new(self.look, self.sections[s].actions[k].clone())
            .variant(crate::button::ButtonVariant::Ghost)
            .size(crate::button::ButtonSize::Sm)
            .focused(self.focus == Some((s, k)))
    }

    fn paint(&self, piece: &str, field: &str, or: &str) -> crate::look::Rgba {
        self.look
            .paint(&format!("detail-pane.base.rest.{piece}"), field)
            .unwrap_or_else(|| self.look.color(or))
    }

    pub fn sections(mut self, sections: impl IntoIterator<Item = PaneSection>) -> Self {
        self.sections = sections.into_iter().collect();
        self
    }

    /// The thing's verbs, on a line at the end.
    pub fn actions(mut self, actions: impl IntoIterator<Item = Button<'a>>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    fn pad_y(&self) -> u16 {
        by_density(self.look, 1, 0)
    }

    /// The terms' column at `width`: the app's, else the longest term (a wide fact's left out),
    /// at most 40 percent of the section.
    fn term_w(&self, s: &PaneSection, width: u16) -> u16 {
        let w = width.saturating_sub(4);
        if let Some(cols) = self.term_width {
            return cols.min(w.saturating_sub(PaneSection::gap()));
        }
        let longest = s
            .facts
            .iter()
            .enumerate()
            .filter(|(i, _)| !s.is_wide(*i))
            .map(|(_, (t, _))| text::width(t))
            .max()
            .unwrap_or(0) as u16;
        longest.min(w * 2 / 5)
    }

    /// Each fact's value as drawn at `width`: wrapped in its column (a URL broken where it reaches
    /// the end), so a long value reads whole; a missing one is one row. A wide fact's value wraps
    /// across the section, under its term.
    fn fact_lines(&self, s: &PaneSection, width: u16) -> Vec<Vec<String>> {
        let across = width.saturating_sub(4);
        let room = across.saturating_sub(PaneSection::gap() + self.term_w(s, width));
        s.facts
            .iter()
            .enumerate()
            .map(|(i, (_, v))| {
                let room = if s.is_wide(i) { across } else { room };
                match v {
                    Some(v) => text::wrap(v, room as usize),
                    None => vec![String::new()],
                }
            })
            .collect()
    }

    /// The rows a section's facts take at `width`: a wide one its term's row too.
    fn fact_rows(&self, s: &PaneSection, width: u16) -> u16 {
        self.fact_lines(s, width)
            .iter()
            .enumerate()
            .map(|(i, l)| l.len().max(1) as u16 + u16::from(s.is_wide(i)))
            .sum()
    }

    /// A section's actions laid out from the heading row's end inward, a column apart: each one's
    /// column offset from the section's start and its width.
    fn section_places(&self, si: usize, width: u16) -> Vec<(u16, u16)> {
        let mut end = width.saturating_sub(4);
        let mut out: Vec<(u16, u16)> = (0..self.sections[si].actions.len())
            .rev()
            .map(|k| {
                let w = self.section_button(si, k).width();
                end = end.saturating_sub(w);
                let at = end;
                end = end.saturating_sub(1);
                (at, w)
            })
            .collect();
        out.reverse();
        out
    }

    /// The summary's lines at `width`.
    fn summary_lines(&self, s: &PaneSection, width: u16) -> Vec<String> {
        s.summary
            .as_deref()
            .map_or_else(Vec::new, |w| text::wrap(w, width.saturating_sub(4) as usize))
    }

    /// The verbs laid out from `x0` in `width`, a column apart, wrapping: each one's place as an
    /// offset (column, line).
    fn verb_places(&self, width: u16) -> Vec<(u16, u16)> {
        let room = width.saturating_sub(4);
        let (mut x, mut line) = (0u16, 0u16);
        let mut out = Vec::new();
        for b in &self.actions {
            let w = b.width();
            if x > 0 && x + w > room {
                x = 0;
                line += 1;
            }
            out.push((x, line));
            x += w + 1;
        }
        out
    }

    /// The rows it takes at `width` columns.
    pub fn height(&self, width: u16) -> u16 {
        let pad = self.pad_y();
        let mut h = 0;
        for (i, s) in self.sections.iter().enumerate() {
            h += pad + 1 + self.summary_lines(s, width).len() as u16 + self.fact_rows(s, width) + s.content_rows + pad;
            if i + 1 < self.sections.len() {
                h += 1;
            }
        }
        if !self.actions.is_empty() {
            let lines = self.verb_places(width).last().map_or(0, |p| p.1 + 1);
            h += 1 + pad + lines + pad;
        }
        h
    }

    /// Where its pieces land when drawn at `area`.
    pub fn layout(&self, area: Rect) -> DetailLayout {
        let mut out = DetailLayout::default();
        let pad = self.pad_y();
        let (x, w) = (area.x + 2, area.width.saturating_sub(4));
        let mut y = area.y;
        for (i, s) in self.sections.iter().enumerate() {
            for (k, (dx, w)) in self.section_places(i, area.width).into_iter().enumerate() {
                let r = Rect::new(x + dx, y + pad, w, 1);
                if r.bottom() <= area.bottom() {
                    out.section_actions.push(((i, k), r));
                }
            }
            y += pad + 1 + self.summary_lines(s, area.width).len() as u16 + self.fact_rows(s, area.width);
            if s.content_rows > 0 {
                out.content
                    .push((i, Rect::new(x, y, w, s.content_rows).intersection(area)));
            }
            y += s.content_rows + pad + u16::from(i + 1 < self.sections.len());
        }
        if !self.actions.is_empty() {
            y += 1 + pad;
            for (k, ((dx, line), b)) in self.verb_places(area.width).into_iter().zip(&self.actions).enumerate() {
                let r = Rect::new(x + dx, y + line, b.width(), 1);
                if r.bottom() <= area.bottom() {
                    out.actions.push((k, r));
                }
            }
        }
        out
    }

    /// The section action a press at `at` lands on, by (section, action).
    pub fn press_section(&self, area: Rect, at: Position) -> Option<(usize, usize)> {
        self.layout(area)
            .section_actions
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }

    /// The verb a press at `at` lands on, by its index.
    pub fn press(&self, area: Rect, at: Position) -> Option<usize> {
        self.layout(area)
            .actions
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }
}

impl Widget for &DetailPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < 8 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c| look.terminal(c);
        let pad = self.pad_y();
        let (x, w) = (area.x + 2, area.width.saturating_sub(4));
        let put = |buf: &mut Buffer, y: u16, x: u16, words: &str, room: u16, style: Style| {
            if y < area.bottom() {
                buf.set_stringn(x, y, words, room as usize, style);
            }
        };
        let layout = self.layout(area);
        let mut y = area.y;
        for (i, s) in self.sections.iter().enumerate() {
            y += pad;
            let heading = TextRole::Badge.style(look).fg(t(self.paint("heading", "ink", "faint")));
            // The heading takes the row up to its actions.
            let head_w = layout
                .section_actions
                .iter()
                .filter(|((si, _), _)| *si == i)
                .map(|(_, r)| r.x)
                .min()
                .map_or(w, |ax| ax.saturating_sub(x + 1));
            put(
                buf,
                y,
                x,
                &text::truncate(&s.title.to_uppercase(), head_w as usize, glyphs.ellipsis),
                head_w,
                heading,
            );
            for ((si, k), r) in &layout.section_actions {
                if *si == i {
                    self.section_button(i, *k).render(*r, buf);
                }
            }
            y += 1;
            let body = TextRole::Body.style(look).fg(t(look.color("foreground")));
            for line in self.summary_lines(s, area.width) {
                put(buf, y, x, &line, w, body);
                y += 1;
            }
            // The terms in one column: the longest, at most 40 percent of the section; each value
            // wrapped in its own column beside it.
            let term_w = self.term_w(s, area.width);
            let term = TextRole::Help
                .style(look)
                .fg(t(self.paint("term", "ink", "muted-foreground")));
            let wrapped = self.fact_lines(s, area.width);
            for (i, ((k, v), lines)) in s.facts.iter().zip(&wrapped).enumerate() {
                if s.is_wide(i) {
                    // A wide fact: its term on a row, its value across under it.
                    put(buf, y, x, &text::truncate(k, w as usize, glyphs.ellipsis), w, term);
                    y += 1;
                    let missing = vec![glyphs.missing.to_string()];
                    let (lines, style) = match v {
                        Some(_) => (lines, body),
                        None => (&missing, TextRole::Body.style(look).fg(t(look.color("faint")))),
                    };
                    for line in lines {
                        put(buf, y, x, line, w, style);
                        y += 1;
                    }
                    continue;
                }
                put(
                    buf,
                    y,
                    x,
                    &text::truncate(k, term_w as usize, glyphs.ellipsis),
                    term_w,
                    term,
                );
                let vx = x + term_w + PaneSection::gap();
                let room = (x + w).saturating_sub(vx);
                let status = s.statuses.iter().find(|(at, _)| *at == i).map(|(_, st)| st);
                match v {
                    // A status: its dot, then its word in its ink.
                    Some(_) if let Some(status) = status => {
                        let (dot, ink) = status.colors(look);
                        put(buf, y, vx, glyphs.status_dot, room, Style::new().fg(t(dot)));
                        let words = text::truncate(status.words(), room.saturating_sub(2) as usize, glyphs.ellipsis);
                        put(
                            buf,
                            y,
                            vx + 2,
                            &words,
                            room.saturating_sub(2),
                            TextRole::Body.style(look).fg(t(ink)),
                        );
                    }
                    Some(_) => {
                        for (n, line) in lines.iter().enumerate() {
                            put(buf, y + n as u16, vx, line, room, body);
                        }
                        y += (lines.len().max(1) - 1) as u16;
                    }
                    None => put(
                        buf,
                        y,
                        vx,
                        glyphs.missing,
                        room,
                        TextRole::Body.style(look).fg(t(look.color("faint"))),
                    ),
                }
                y += 1;
            }
            y += s.content_rows + pad;
            // A rule under every section but the last.
            if i + 1 < self.sections.len() {
                if y < area.bottom() {
                    let rule = self.paint("section", "rule", "border");
                    for rx in area.x..area.right() {
                        buf[(rx, y)].set_symbol(glyphs.rule).set_fg(t(rule));
                    }
                }
                y += 1;
            }
        }
        if !self.actions.is_empty() {
            if y < area.bottom() {
                let rule = self.paint("section", "rule", "border");
                for rx in area.x..area.right() {
                    buf[(rx, y)].set_symbol(glyphs.rule).set_fg(t(rule));
                }
            }
            for (k, r) in self.layout(area).actions {
                self.actions[k].clone().render(r, buf);
            }
        }
    }
}
