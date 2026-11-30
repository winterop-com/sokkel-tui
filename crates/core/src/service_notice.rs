//! ServiceNotice, from sokkel-design `parts/service-notice` (preview).
//!
//! A notice of trouble on a line, as a traffic page lists them: an incident, work under way or work
//! planned, its stretch and times, unfolding into what happens, the lines and stations it may touch,
//! and links out.
//!
//! In cells (the spec has no `cells` note; sokkel-tui's reading, proposal c19) it is an
//! [`Unfoldable`]: its row the kind's mark (`status-dot`, 10 px is one cell, in the kind's `mark`
//! paint) a column before the stretch; while folded, the times under it at the indent, wrapping as
//! the room needs. Each time is its word in `muted-foreground` and its value in the foreground, a
//! column between (the space), a column between times (12 px). Unfolded, what it holds starts at
//! the indent: the times in the help role, what happens wrapped at most 65 columns wide (the reading
//! measure, 65ch), then the lines, the stations and the links, each under its head in the help role
//! and `muted-foreground` (6 px under a head is no row). The sections are a blank row apart at
//! regular, none at compact (12 px). A line is its badge ([`crate::LineBadge`], `md`, each as wide as the
//! widest so the names line up) a column before where it runs (8 px); the stations are joined by commas and wrapped; the links flow in a row, two
//! columns apart (16 px), wrapping, each its label in `primary-ink` and a column then the external
//! mark (sokkel-tui's own `↗`, ASCII `^`, as the chip's), underlined under the pointer. Tab reaches
//! the row, then each link while unfolded ([`ServiceNotice::stops`]); keyboard focus on a link is the
//! ring in the cells beside it, reverse video without color. The kind's name, said to a screen
//! reader before the stretch, is the status line's tip while the row has focus, and a link's tip
//! says it opens another site. Following a link is the app's ([`NoticeEvent::Follow`]).

use crate::chip::{put, ring};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::line_badge::{LineSize, TransitLine};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use crate::unfoldable::{INDENT, Unfoldable};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The reading measure the body wraps at: 65 characters.
pub const MEASURE: u16 = 65;

/// What a notice tells of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Something that happened: the mark in critical.
    Incident,
    /// Work under way: the mark in warning.
    Work,
    /// Work planned ahead: the mark in info.
    Planned,
}

impl NoticeKind {
    /// The state its mark's paint names.
    pub fn key(self) -> &'static str {
        match self {
            NoticeKind::Incident => "incident",
            NoticeKind::Work => "work",
            NoticeKind::Planned => "rest",
        }
    }
}

/// A link out: its label and its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeLink {
    pub label: String,
    pub href: String,
}

impl NoticeLink {
    pub fn new(label: impl Into<String>, href: impl Into<String>) -> NoticeLink {
        NoticeLink {
            label: label.into(),
            href: href.into(),
        }
    }
}

/// A notice's stops: its row, and each link while unfolded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticePart {
    Row,
    Link(usize),
}

/// What the reader asked of a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeEvent {
    /// Unfold (true) or fold (false).
    Open(bool),
    /// Follow the link at this index: the app opens its address.
    Follow(usize),
}

/// A service notice's words, with the spec's English defaults (`serviceNotice.*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceNoticeWords {
    pub from: String,
    pub to: String,
    pub updated: String,
    pub lines: String,
    pub stations: String,
    pub links: String,
    pub leaves: String,
    pub incident: String,
    pub work: String,
    pub planned: String,
}

impl Default for ServiceNoticeWords {
    fn default() -> ServiceNoticeWords {
        ServiceNoticeWords {
            from: "From".into(),
            to: "To".into(),
            updated: "Updated".into(),
            lines: "Lines that may be affected".into(),
            stations: "Stations that may be affected".into(),
            links: "More about your journey".into(),
            leaves: "Opens another site".into(),
            incident: "Incident".into(),
            work: "Work under way".into(),
            planned: "Planned work".into(),
        }
    }
}

/// Where a notice's pieces landed in its area.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoticeLayout {
    pub row: Rect,
    /// Each link's label and mark, by index; only while unfolded.
    pub links: Vec<Rect>,
}

/// A piece of what it holds, one row each.
enum Piece {
    Times(Vec<(String, String)>, Style),
    Text(String, Style),
    Line(usize),
    Links(Vec<usize>),
    Blank,
}

/// A service notice. Build it each frame with whether it is open, draw it, and hand it keys and
/// presses.
#[derive(Debug, Clone)]
pub struct ServiceNotice<'a> {
    look: &'a Look,
    title: String,
    kind: NoticeKind,
    from: Option<String>,
    to: Option<String>,
    updated: Option<String>,
    body: Option<String>,
    lines: Vec<TransitLine>,
    stations: Vec<String>,
    links: Vec<NoticeLink>,
    open: bool,
    focused: Option<NoticePart>,
    hovered: Option<NoticePart>,
    words: ServiceNoticeWords,
}

impl<'a> ServiceNotice<'a> {
    /// A notice about `title`, the stretch or the station.
    pub fn new(look: &'a Look, title: impl Into<String>, kind: NoticeKind) -> ServiceNotice<'a> {
        ServiceNotice {
            look,
            title: title.into(),
            kind,
            from: None,
            to: None,
            updated: None,
            body: None,
            lines: Vec::new(),
            stations: Vec::new(),
            links: Vec::new(),
            open: false,
            focused: None,
            hovered: None,
            words: ServiceNoticeWords::default(),
        }
    }

    /// When it starts, as the app writes it.
    pub fn from(mut self, from: impl Into<String>) -> Self {
        self.from = Some(from.into());
        self
    }

    /// When it ends; an incident may have none yet.
    pub fn to(mut self, to: impl Into<String>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// When it was last changed.
    pub fn updated(mut self, updated: impl Into<String>) -> Self {
        self.updated = Some(updated.into());
        self
    }

    /// What happens, in a sentence or two.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// The lines it may touch.
    pub fn lines(mut self, lines: impl IntoIterator<Item = TransitLine>) -> Self {
        self.lines = lines.into_iter().collect();
        self
    }

    /// The stations it may touch.
    pub fn stations<S: Into<String>>(mut self, stations: impl IntoIterator<Item = S>) -> Self {
        self.stations = stations.into_iter().map(Into::into).collect();
        self
    }

    /// Links out, each opening another site.
    pub fn links(mut self, links: impl IntoIterator<Item = NoticeLink>) -> Self {
        self.links = links.into_iter().collect();
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn focused(mut self, part: Option<NoticePart>) -> Self {
        self.focused = part;
        self
    }

    pub fn hovered(mut self, part: Option<NoticePart>) -> Self {
        self.hovered = part;
        self
    }

    pub fn words(mut self, words: ServiceNoticeWords) -> Self {
        self.words = words;
        self
    }

    pub fn kind(&self) -> NoticeKind {
        self.kind
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The kind's name.
    pub fn kind_text(&self) -> &str {
        match self.kind {
            NoticeKind::Incident => &self.words.incident,
            NoticeKind::Work => &self.words.work,
            NoticeKind::Planned => &self.words.planned,
        }
    }

    /// The mark's color, opaque.
    pub fn mark_color(&self) -> Rgba {
        let key = format!("service-notice.base.{}.mark", self.kind.key());
        self.look.paint(&key, "mark").unwrap_or_else(|| {
            self.look.color(match self.kind {
                NoticeKind::Incident => "critical",
                NoticeKind::Work => "warning",
                NoticeKind::Planned => "info",
            })
        })
    }

    /// Its stops in Tab order: the row, then each link while unfolded.
    pub fn stops(&self) -> Vec<NoticePart> {
        let mut out = vec![NoticePart::Row];
        if self.open {
            out.extend((0..self.links.len()).map(NoticePart::Link));
        }
        out
    }

    fn times(&self) -> Vec<(String, String)> {
        let w = &self.words;
        [(&w.from, &self.from), (&w.to, &self.to), (&w.updated, &self.updated)]
            .into_iter()
            .filter_map(|(word, v)| v.as_ref().map(|v| (word.clone(), v.clone())))
            .collect()
    }

    /// The times wrapped into rows at `width`: each time whole, a column between.
    fn time_rows(&self, width: u16) -> Vec<Vec<(String, String)>> {
        let mut rows: Vec<Vec<(String, String)>> = Vec::new();
        let mut used = 0usize;
        for (word, value) in self.times() {
            let w = text::width(&word) + 1 + text::width(&value);
            match rows.last_mut() {
                Some(row) if used + 1 + w <= width as usize => {
                    used += 1 + w;
                    row.push((word, value));
                }
                _ => {
                    used = w;
                    rows.push(vec![(word, value)]);
                }
            }
        }
        rows
    }

    /// The links flowed into rows at `width`: each label, a column and the mark, two columns apart.
    fn link_rows(&self, width: u16) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut used = 0usize;
        for (k, l) in self.links.iter().enumerate() {
            let w = self.link_width(l) as usize;
            match rows.last_mut() {
                Some(row) if used + 2 + w <= width as usize => {
                    used += 2 + w;
                    row.push(k);
                }
                _ => {
                    used = w;
                    rows.push(vec![k]);
                }
            }
        }
        rows
    }

    /// The lines' badges stand as wide as the widest, so where each runs lines up.
    fn badge_width(&self) -> u16 {
        self.lines
            .iter()
            .map(|l| l.badge(self.look, LineSize::Md).width())
            .max()
            .unwrap_or(0)
    }

    fn link_width(&self, l: &NoticeLink) -> u16 {
        (text::width(&l.label) + 1 + text::width(self.look.glyphs().external)) as u16
    }

    /// The width what it holds is laid out in: the area less the indent and the end's pad column.
    fn inner_width(width: u16) -> u16 {
        width.saturating_sub(INDENT + 1)
    }

    /// What it holds while open, a row each.
    fn pieces(&self, width: u16) -> Vec<Piece> {
        let look = self.look;
        let w = Self::inner_width(width);
        let gap = crate::cells::gap_rows(look, 12.0);
        let quiet = look.color("muted-foreground");
        let head = TextRole::Help
            .style(look)
            .fg(look.terminal(look.paint("service-notice.base.rest.head", "ink").unwrap_or(quiet)));
        let body = TextRole::Body.style(look).fg(look.token("foreground"));
        let mut sections: Vec<Vec<Piece>> = Vec::new();
        let times = self.time_rows(w);
        if !times.is_empty() {
            let st = TextRole::Help.style(look);
            sections.push(times.into_iter().map(|r| Piece::Times(r, st)).collect());
        }
        if let Some(b) = &self.body {
            let lines = text::wrap(b, w.min(MEASURE) as usize);
            sections.push(lines.into_iter().map(|l| Piece::Text(l, body)).collect());
        }
        if !self.lines.is_empty() {
            let mut s = vec![Piece::Text(self.words.lines.clone(), head)];
            s.extend((0..self.lines.len()).map(Piece::Line));
            sections.push(s);
        }
        if !self.stations.is_empty() {
            let mut s = vec![Piece::Text(self.words.stations.clone(), head)];
            let joined = self.stations.join(", ");
            s.extend(
                text::wrap(&joined, w as usize)
                    .into_iter()
                    .map(|l| Piece::Text(l, body)),
            );
            sections.push(s);
        }
        if !self.links.is_empty() {
            let mut s = vec![Piece::Text(self.words.links.clone(), head)];
            s.extend(self.link_rows(w).into_iter().map(Piece::Links));
            sections.push(s);
        }
        let mut out = Vec::new();
        for (k, s) in sections.into_iter().enumerate() {
            if k > 0 {
                out.extend((0..gap).map(|_| Piece::Blank));
            }
            out.extend(s);
        }
        out
    }

    fn unfoldable(&self, width: u16) -> Unfoldable<'a> {
        let content = if self.open { self.pieces(width).len() as u16 } else { 0 };
        Unfoldable::new(self.look, self.title.clone())
            .mark(self.look.glyphs().status_dot, self.mark_color())
            .open(self.open)
            .content_rows(content)
            .focused(self.focused == Some(NoticePart::Row))
            .hovered(self.hovered == Some(NoticePart::Row))
    }

    /// The rows it takes at `width`: the row, then the times while folded or what it holds.
    pub fn height(&self, width: u16) -> u16 {
        if self.open {
            1 + self.pieces(width).len() as u16
        } else {
            1 + self.time_rows(Self::inner_width(width)).len() as u16
        }
    }

    /// Where its row and its links landed in `area`.
    pub fn layout(&self, area: Rect) -> NoticeLayout {
        let row = Rect::new(area.x, area.y, area.width, area.height.min(1));
        let mut links = vec![Rect::default(); self.links.len()];
        if self.open {
            let x0 = area.x + INDENT;
            for (k, p) in self.pieces(area.width).iter().enumerate() {
                let y = area.y + 1 + k as u16;
                if y >= area.bottom() {
                    break;
                }
                if let Piece::Links(ids) = p {
                    let mut x = x0;
                    for &i in ids {
                        let w = self.link_width(&self.links[i]);
                        links[i] = Rect::new(x, y, w, 1).intersection(area);
                        x += w + 2;
                    }
                }
            }
        }
        NoticeLayout { row, links }
    }

    /// The part at `at` in `area`.
    pub fn part_at(&self, area: Rect, at: Position) -> Option<NoticePart> {
        let l = self.layout(area);
        if l.row.contains(at) {
            return Some(NoticePart::Row);
        }
        l.links.iter().position(|r| r.contains(at)).map(NoticePart::Link)
    }

    /// A key while `part` has focus: Enter or Space on the row unfolds or folds it, Enter on a link
    /// follows it.
    pub fn handle(&self, part: NoticePart, key: KeyPress) -> Option<NoticeEvent> {
        if key.ctrl || key.alt {
            return None;
        }
        match part {
            NoticePart::Row if matches!(key.key, Key::Enter | Key::Char(' ')) => Some(NoticeEvent::Open(!self.open)),
            NoticePart::Link(i) if self.open && i < self.links.len() && key.key == Key::Enter => {
                Some(NoticeEvent::Follow(i))
            }
            _ => None,
        }
    }

    /// A pointer event in `area`: a press on the row unfolds or folds it, on a link follows it.
    pub fn pointer(&self, area: Rect, p: Pointer) -> Option<NoticeEvent> {
        if p.kind != PointerKind::Press {
            return None;
        }
        match self.part_at(area, p.at)? {
            NoticePart::Row => Some(NoticeEvent::Open(!self.open)),
            NoticePart::Link(i) => Some(NoticeEvent::Follow(i)),
        }
    }

    /// What the status line says: the kind and the stretch on the row, a link's label and address
    /// and that it opens another site.
    pub fn tip(&self) -> Option<String> {
        match self.focused.or(self.hovered)? {
            NoticePart::Row => Some(format!("{}: {}", self.kind_text(), self.title)),
            NoticePart::Link(i) => {
                let l = self.links.get(i)?;
                Some(format!("{}, {} ({})", l.label, l.href, self.words.leaves))
            }
        }
    }

    fn draw_times(&self, buf: &mut Buffer, x0: u16, y: u16, end: u16, row: &[(String, String)], role: Style) {
        let look = self.look;
        let quiet = look
            .paint("service-notice.base.rest.times", "ink")
            .unwrap_or_else(|| look.color("muted-foreground"));
        let word_st = role.fg(look.terminal(quiet));
        let value_st = role.fg(look.token("foreground"));
        let mut x = x0;
        for (k, (word, value)) in row.iter().enumerate() {
            if k > 0 {
                x += 1;
            }
            x = put(buf, x, y, end, word, word_st) + 1;
            x = put(buf, x, y, end, value, value_st);
        }
    }
}

impl Widget for ServiceNotice<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &ServiceNotice<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width < INDENT + 4 || area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let u = self.unfoldable(area.width);
        (&u).render(area, buf);
        let x0 = area.x + INDENT;
        let end = area.right().saturating_sub(1);
        let w = ServiceNotice::inner_width(area.width);
        if !self.open {
            for (k, row) in self.time_rows(w).iter().enumerate() {
                let y = area.y + 1 + k as u16;
                if y >= area.bottom() {
                    break;
                }
                self.draw_times(buf, x0, y, end, row, TextRole::Body.style(look));
            }
            return;
        }
        let link_ink = look
            .paint("service-notice.base.rest.link", "ink")
            .unwrap_or_else(|| look.color("primary-ink"));
        for (k, p) in self.pieces(area.width).iter().enumerate() {
            let y = area.y + 1 + k as u16;
            if y >= area.bottom() {
                break;
            }
            match p {
                Piece::Blank => {}
                Piece::Times(row, role) => self.draw_times(buf, x0, y, end, row, *role),
                Piece::Text(s, st) => {
                    put(buf, x0, y, end, &text::truncate(s, w as usize, glyphs.ellipsis), *st);
                }
                Piece::Line(i) => {
                    let line = &self.lines[*i];
                    let b = line.badge(look, LineSize::Md).min_width(self.badge_width());
                    let bw = b.width();
                    (&b).render(Rect::new(x0, y, bw.min(w), 1), buf);
                    if let Some(name) = &line.name {
                        let nx = x0 + bw + 1;
                        let room = end.saturating_sub(nx) as usize;
                        let st = TextRole::Body.style(look).fg(look.token("foreground"));
                        put(buf, nx, y, end, &text::truncate(name, room, glyphs.ellipsis), st);
                    }
                }
                Piece::Links(ids) => {
                    let mut x = x0;
                    for &i in ids {
                        let l = &self.links[i];
                        let lw = self.link_width(l);
                        let part = NoticePart::Link(i);
                        let mut st = Style::new().fg(t(link_ink));
                        if self.hovered == Some(part) {
                            st = st.add_modifier(Modifier::UNDERLINED);
                        }
                        let room = end.saturating_sub(x).saturating_sub(2) as usize;
                        let label = text::truncate(&l.label, room, glyphs.ellipsis);
                        let after = put(buf, x, y, end, &label, TextRole::Body.style(look).patch(st));
                        put(
                            buf,
                            after + 1,
                            y,
                            end + 1,
                            glyphs.external,
                            Style::new().fg(t(link_ink)),
                        );
                        if self.focused == Some(part) {
                            let r = Rect::new(x, y, lw.min(end.saturating_sub(x) + 1), 1);
                            let c = look
                                .ring("unfoldable.base.focus.row", "ring")
                                .unwrap_or_else(|| look.color("ring"));
                            ring(look, buf, r, c);
                        }
                        x += lw + 2;
                    }
                }
            }
        }
    }
}
