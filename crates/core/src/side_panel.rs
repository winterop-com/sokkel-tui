//! SidePanel's head, from sokkel-design `parts/side-panel`: the bar over the panel's content with
//! its tabs, or its title when it has one tab, and the sizes its resize edge keeps to. The panel's
//! column itself (its ground, its start edge, the sheet below lg) is the shell's
//! ([`crate::Shell::panel`], [`crate::Shell::panel_head`]); its sections are
//! [`crate::PaneSection`]'s.
//!
//! In cells (the part's `cells` note): the head is one row padded a column at its start, then its
//! rule, a row of the box glyphs' across in `border-strong` meeting the panel's edge in a tee. A tab
//! is its label padded a column at each end, tabs a column apart, in `muted-foreground`; the shown
//! one on `secondary` in `foreground`; keyboard focus the focus ring's bars in `ring` in the column
//! beside each end. When the labels do not fit and every tab has an icon, each tab stands as its
//! icon (its label said in the status line while it has focus); when one has none they keep their
//! labels and the row scrolls sideways to the shown tab. With one tab and `soleTab` title, the
//! head is the shown tab's label in `foreground`, cut with the ellipsis.
//!
//! The head's end keeps 6 columns (`headEnd`, 48 px) for the shell's panel toggle, which stands in
//! its corner while the panel is a column and open; in the sheet below lg it keeps 1 (`headEndSheet`,
//! 8 px). A tab never runs under the toggle.

use crate::keys::{Key, KeyPress};
use crate::look::{Look, Rgba};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

/// One of the panel's tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelTab {
    pub id: String,
    pub label: String,
    /// A glyph the tab stands as when the labels do not fit.
    pub icon: Option<String>,
}

impl PanelTab {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> PanelTab {
        PanelTab {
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

/// How a panel with one tab heads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoleTab {
    /// A heading naming the panel.
    #[default]
    Title,
    /// A tab row of one, for a panel whose tabs come and go.
    Tab,
}

/// The words a side panel says, with the spec's English defaults, each under its message id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidePanelWords {
    /// `sidePanel.resize`: the resize edge's name, said while it has focus.
    pub resize: String,
}

impl Default for SidePanelWords {
    fn default() -> Self {
        SidePanelWords {
            resize: "Resize the side panel".into(),
        }
    }
}

impl SidePanelWords {
    /// A word by its message id (`sidePanel.resize`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id {
            "sidePanel.resize" => Some(&self.resize),
            _ => None,
        }
    }
}

/// What a key on a tab did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanelEvent {
    Ignored,
    /// Focus moved to the tab at this place, without showing it.
    Focus(usize),
    /// The tab at this place is shown now.
    Show(usize),
}

/// Where the head put its pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidePanelLayout {
    /// Each tab drawn, by its place.
    pub tabs: Vec<(usize, Rect)>,
    /// The title's row, when the head is a title.
    pub title: Option<Rect>,
    /// The content's room, under the head's rule.
    pub content: Rect,
}

/// The head of a side panel: its tabs or its title over a rule.
#[derive(Debug, Clone)]
pub struct SidePanel<'a> {
    look: &'a Look,
    tabs: Vec<PanelTab>,
    active: usize,
    sole_tab: SoleTab,
    focus: Option<usize>,
    hover: Option<usize>,
    sheet: bool,
    words: SidePanelWords,
}

impl<'a> SidePanel<'a> {
    pub fn new(look: &'a Look, tabs: impl IntoIterator<Item = PanelTab>) -> SidePanel<'a> {
        SidePanel {
            look,
            tabs: tabs.into_iter().collect(),
            active: 0,
            sole_tab: SoleTab::Title,
            focus: None,
            hover: None,
            sheet: false,
            words: SidePanelWords::default(),
        }
    }

    /// The shown tab, by its place.
    pub fn active(mut self, k: usize) -> Self {
        self.active = k.min(self.tabs.len().saturating_sub(1));
        self
    }

    pub fn sole_tab(mut self, sole: SoleTab) -> Self {
        self.sole_tab = sole;
        self
    }

    /// Keyboard focus on a tab, by its place: its ring is drawn.
    pub fn focused(mut self, tab: Option<usize>) -> Self {
        self.focus = tab;
        self
    }

    /// The pointer over a tab, by its place.
    pub fn hovered(mut self, tab: Option<usize>) -> Self {
        self.hover = tab;
        self
    }

    /// Drawn in the shell's sheet below lg: the head names the shown tab.
    pub fn sheet(mut self, on: bool) -> Self {
        self.sheet = on;
        self
    }

    pub fn words(mut self, words: SidePanelWords) -> Self {
        self.words = words;
        self
    }

    pub fn panel_words(&self) -> &SidePanelWords {
        &self.words
    }

    pub fn tabs(&self) -> &[PanelTab] {
        &self.tabs
    }

    /// The shown tab, by its place.
    pub fn active_tab(&self) -> usize {
        self.active
    }

    /// The widths the edge keeps the panel between, in columns: its least, its own and its most
    /// (280, 352 and 640 px).
    pub fn sizes() -> (u16, u16, u16) {
        (
            crate::cells::cols(280.0),
            crate::cells::cols(352.0),
            crate::cells::cols(640.0),
        )
    }

    /// The rows the head takes: its row and its rule.
    pub fn height() -> u16 {
        2
    }

    /// Whether the head is a title rather than a row of tabs: one tab with `soleTab` title, or
    /// the shell's sheet.
    pub fn titled(&self) -> bool {
        self.sheet || self.tabs.len() == 1 && self.sole_tab == SoleTab::Title
    }

    /// The columns the head's row keeps for its title or tabs in `width`: a column at its start,
    /// and at its end 6 for the shell's panel toggle (1 in the sheet).
    fn room(&self, width: u16) -> u16 {
        let end = if self.sheet { 1 } else { 6 };
        width.saturating_sub(1 + end)
    }

    /// Whether each tab stands as its icon in `room` columns: the labels do not fit, and every
    /// tab has one.
    fn as_icons(&self, room: u16) -> bool {
        let labels: u16 = self.tabs.iter().map(|t| text::width(&t.label) as u16 + 3).sum();
        labels.saturating_sub(1) > room && self.tabs.iter().all(|t| t.icon.is_some())
    }

    fn tab_w(&self, k: usize, icons: bool) -> u16 {
        let t = &self.tabs[k];
        if icons {
            text::width(t.icon.as_deref().unwrap_or("")) as u16 + 2
        } else {
            text::width(&t.label) as u16 + 2
        }
    }

    /// Where its pieces land in the panel's room `area` (inside its edge).
    pub fn layout(&self, area: Rect) -> SidePanelLayout {
        let head = Rect { height: 1, ..area };
        let content = Rect {
            y: area.y + Self::height().min(area.height),
            height: area.height.saturating_sub(Self::height()),
            ..area
        };
        let mut out = SidePanelLayout {
            content,
            ..SidePanelLayout::default()
        };
        if self.tabs.is_empty() || area.height == 0 {
            return out;
        }
        // A column at the start; at the end the toggle's room, or a column in the sheet.
        let (x0, room) = (head.x + 1, self.room(head.width));
        if self.titled() {
            out.title = Some(Rect::new(x0, head.y, room, 1));
            return out;
        }
        let icons = self.as_icons(room);
        let widths: Vec<u16> = (0..self.tabs.len()).map(|k| self.tab_w(k, icons)).collect();
        // Scrolled sideways so the shown tab (or the focused one) is in view.
        let keep = self.focus.unwrap_or(self.active).min(self.tabs.len() - 1);
        let mut first = 0;
        while first < keep
            && widths[first..=keep]
                .iter()
                .map(|w| w + 1)
                .sum::<u16>()
                .saturating_sub(1)
                > room
        {
            first += 1;
        }
        let mut x = x0;
        for (k, &w) in widths.iter().enumerate().skip(first) {
            if x + w > x0 + room {
                break;
            }
            out.tabs.push((k, Rect::new(x, head.y, w, 1)));
            x += w + 1;
        }
        out
    }

    /// The tab a press at `at` lands on.
    pub fn hit(&self, area: Rect, at: Position) -> Option<usize> {
        self.layout(area)
            .tabs
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }

    /// A key on the focused tab `at`: Left and Right move focus to the tab before or after,
    /// wrapping, Home and End to the first or the last, without showing it; Enter or Space shows it.
    pub fn key(&self, at: usize, key: KeyPress) -> SidePanelEvent {
        let n = self.tabs.len();
        if n == 0 || key.ctrl || key.alt {
            return SidePanelEvent::Ignored;
        }
        match key.key {
            Key::Left => SidePanelEvent::Focus((at + n - 1) % n),
            Key::Right => SidePanelEvent::Focus((at + 1) % n),
            Key::Home => SidePanelEvent::Focus(0),
            Key::End => SidePanelEvent::Focus(n - 1),
            Key::Enter | Key::Char(' ') => SidePanelEvent::Show(at),
            _ => SidePanelEvent::Ignored,
        }
    }

    /// What the status line says while the tab `k` has focus: its label, when it stands as its
    /// icon.
    pub fn tip(&self, area: Rect, k: usize) -> Option<String> {
        let room = self.room(area.width);
        (!self.titled() && self.as_icons(room)).then(|| self.tabs.get(k).map(|t| t.label.clone()))?
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        self.look.paint(&format!("side-panel.base.{key}"), field)
    }

    /// Draw the head in the panel's room `area`; `edge` says the panel draws its start edge in the
    /// column before `area`, which the head's rule meets in a tee.
    pub fn render(&self, area: Rect, buf: &mut Buffer, edge: bool) {
        let area = area.intersection(buf.area);
        if area.width < 4 || area.height < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = self
            .paint(if self.sheet { "sheet.panel" } else { "rest.panel" }, "ground")
            .unwrap_or_else(|| look.color("sidebar"));
        let l = self.layout(area);
        if let Some(r) = l.title {
            let ink = self
                .paint("rest.title", "ink")
                .unwrap_or_else(|| look.color("sidebar-foreground"));
            let label = self.tabs.get(self.active).map_or("", |t| t.label.as_str());
            buf.set_string(
                r.x,
                r.y,
                text::truncate(label, r.width as usize, glyphs.ellipsis),
                TextRole::Label.style(look).fg(t(ink)).bg(t(ground)),
            );
        }
        let icons = !self.titled() && self.as_icons(self.room(area.width));
        for (k, r) in &l.tabs {
            let state = if *k == self.active {
                "selected"
            } else if self.hover == Some(*k) {
                "hover"
            } else {
                "rest"
            };
            let key = format!("{state}.tab");
            let tg = self.paint(&key, "ground").unwrap_or(ground);
            let ti = self
                .paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            let role = if *k == self.active {
                TextRole::Label
            } else {
                TextRole::Body
            };
            let style = role.style(look).fg(t(ti)).bg(t(tg));
            buf.set_style(*r, Style::new().bg(t(tg)));
            let tab = &self.tabs[*k];
            let words = if icons {
                tab.icon.clone().unwrap_or_default()
            } else {
                tab.label.clone()
            };
            buf.set_string(r.x + 1, r.y, words, style);
            if self.focus == Some(*k) {
                let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
                if r.x > area.x {
                    buf.set_string(r.x - 1, r.y, glyphs.ring_start, ring);
                }
                if r.right() < area.right() {
                    buf.set_string(r.right(), r.y, glyphs.ring_end, ring);
                }
            }
        }
        // The rule under the head, meeting the edge in a tee.
        let rule = self
            .paint("rest.head", "rule")
            .unwrap_or_else(|| look.color("border-strong"));
        let boxes = look.box_glyphs("radius-surface");
        let y = area.y + 1;
        for x in area.x..area.right() {
            buf[(x, y)].set_symbol(boxes.across).set_fg(t(rule)).set_bg(t(ground));
        }
        if edge && area.x > buf.area.x {
            buf[(area.x - 1, y)].set_symbol(boxes.tee_start).set_fg(t(rule));
        }
    }
}

/// The side panel's tabs as a strip at the foot of the window, below md (patterns/shell
/// `panelStrip`; sokkel-ui `PanelTabStrip`): a press on a tab raises the panel as a sheet on that
/// tab, another tab switches the sheet to it, the open tab lowers it. While the sheet is down no
/// tab is chosen.
///
/// In cells (sokkel-tui's reading, proposal c26; the shell's `cells` note says nothing of it yet):
/// the strip's top border is a rule row of the box glyphs' across in `border-strong`, on the
/// `sidebar` ground; then the tabs, sharing the row's width less a column at each end (`px-2`),
/// a column apart (`gap-1`). A tab with an icon is two rows, its icon over its label as the rail's
/// strip entry stands, the label in the help role; the strip's tabs are one row when none has an
/// icon. The 56 px (`spacing-shell-tabs`) is the rows the tabs need, as a bar's height is. Rest in
/// `muted-foreground`, hover on `hover`, the open tab on `secondary` in `foreground` in the label
/// role (side-panel's `tab` paints); keyboard focus the focus ring's bars in `ring` in the column
/// beside each end.
#[derive(Debug, Clone)]
pub struct PanelStrip<'a> {
    look: &'a Look,
    tabs: Vec<PanelTab>,
    active: usize,
    open: bool,
    focus: Option<usize>,
    hover: Option<usize>,
}

impl<'a> PanelStrip<'a> {
    pub fn new(look: &'a Look, tabs: impl IntoIterator<Item = PanelTab>) -> PanelStrip<'a> {
        PanelStrip {
            look,
            tabs: tabs.into_iter().collect(),
            active: 0,
            open: false,
            focus: None,
            hover: None,
        }
    }

    /// The panel's shown tab, by its place: the one Tab reaches.
    pub fn active(mut self, k: usize) -> Self {
        self.active = k.min(self.tabs.len().saturating_sub(1));
        self
    }

    /// Whether the sheet is up: the shown tab is then chosen.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Keyboard focus on a tab, by its place: its ring is drawn.
    pub fn focused(mut self, tab: Option<usize>) -> Self {
        self.focus = tab;
        self
    }

    /// The pointer over a tab, by its place.
    pub fn hovered(mut self, tab: Option<usize>) -> Self {
        self.hover = tab;
        self
    }

    /// The rows the strip takes for `tabs`: its rule, and two rows a tab where one has an icon,
    /// else one.
    pub fn height(tabs: &[PanelTab]) -> u16 {
        if tabs.is_empty() {
            0
        } else if tabs.iter().any(|t| t.icon.is_some()) {
            3
        } else {
            2
        }
    }

    /// Each tab's place in the strip's `area` (its rule row included), by its place.
    pub fn layout(&self, area: Rect) -> Vec<(usize, Rect)> {
        let n = self.tabs.len() as u16;
        if n == 0 || area.height < 2 {
            return Vec::new();
        }
        let rows = area.height - 1;
        let room = area.width.saturating_sub(2 + n - 1);
        let (each, over) = (room / n, room % n);
        if each == 0 {
            return Vec::new();
        }
        let mut x = area.x + 1;
        (0..n)
            .map(|k| {
                let w = each + u16::from(k < over);
                let r = Rect::new(x, area.y + 1, w, rows);
                x += w + 1;
                (k as usize, r)
            })
            .collect()
    }

    /// The tab a press at `at` lands on.
    pub fn hit(&self, area: Rect, at: Position) -> Option<usize> {
        self.layout(area)
            .into_iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| k)
    }

    /// A key on the focused tab `at`: Left and Right move focus to the tab before or after,
    /// wrapping, Home and End to the first or the last, without pressing it; Enter or Space
    /// presses it ([`SidePanelEvent::Show`]: the app raises, switches or lowers the sheet).
    pub fn key(&self, at: usize, key: KeyPress) -> SidePanelEvent {
        let n = self.tabs.len();
        if n == 0 || key.ctrl || key.alt {
            return SidePanelEvent::Ignored;
        }
        match key.key {
            Key::Left => SidePanelEvent::Focus((at + n - 1) % n),
            Key::Right => SidePanelEvent::Focus((at + 1) % n),
            Key::Home => SidePanelEvent::Focus(0),
            Key::End => SidePanelEvent::Focus(n - 1),
            Key::Enter | Key::Char(' ') => SidePanelEvent::Show(at),
            _ => SidePanelEvent::Ignored,
        }
    }

    fn paint(&self, key: &str, field: &str) -> Option<Rgba> {
        self.look.paint(&format!("side-panel.base.{key}"), field)
    }

    /// Draw the strip in `area`: its rule on the first row, its tabs under it.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.height == 0 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let ground = self
            .paint("rest.panel", "ground")
            .unwrap_or_else(|| look.color("sidebar"));
        ratatui::widgets::Widget::render(ratatui::widgets::Clear, area, buf);
        buf.set_style(area, Style::new().bg(t(ground)));
        let rule = self
            .paint("rest.head", "rule")
            .unwrap_or_else(|| look.color("border-strong"));
        let across = look.box_glyphs("radius-surface").across;
        for x in area.x..area.right() {
            buf[(x, area.y)].set_symbol(across).set_fg(t(rule)).set_bg(t(ground));
        }
        for (k, r) in self.layout(area) {
            let tab = &self.tabs[k];
            let chosen = self.open && k == self.active;
            let state = if chosen {
                "selected"
            } else if self.hover == Some(k) {
                "hover"
            } else {
                "rest"
            };
            let key = format!("{state}.tab");
            let tg = self.paint(&key, "ground").unwrap_or(ground);
            let ti = self
                .paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            buf.set_style(r, Style::new().bg(t(tg)));
            let room = r.width.saturating_sub(2) as usize;
            let centered = |words: &str| r.x + 1 + (room as u16).saturating_sub(text::width(words) as u16) / 2;
            let mut y = r.y;
            if let Some(icon) = tab.icon.as_deref().filter(|_| r.height > 1) {
                buf.set_string(centered(icon), y, icon, Style::new().fg(t(ti)).bg(t(tg)));
                y += 1;
            }
            let role = if chosen {
                TextRole::Label
            } else if r.height > 1 {
                TextRole::Help
            } else {
                TextRole::Body
            };
            let label = text::truncate(&tab.label, room, glyphs.ellipsis);
            buf.set_string(centered(&label), y, &label, role.style(look).fg(t(ti)).bg(t(tg)));
            if self.focus == Some(k) {
                let ring = Style::new().fg(t(look.color("ring"))).bg(t(ground));
                for y in r.y..r.bottom() {
                    buf.set_string(r.x - 1, y, glyphs.ring_start, ring);
                    if r.right() < area.right() {
                        buf.set_string(r.right(), y, glyphs.ring_end, ring);
                    }
                }
            }
        }
    }
}
