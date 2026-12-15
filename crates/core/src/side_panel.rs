//! SidePanel's head, from sokkel-design `parts/side-panel`: the bar over the panel's content with
//! its tabs, or its title when it has one tab, and the sizes its resize edge keeps to. The panel's
//! column itself (its ground, its start edge, the sheet below lg) is the shell's
//! ([`crate::Shell::panel`], [`crate::Shell::panel_head`]); its sections are
//! [`crate::PaneSection`]'s.
//!
//! In cells (the part's `cells` note): the head is one row padded a column at its start, then its
//! rule, a row of the box glyphs' across in `border-strong` meeting the panel's edge in a tee. Its
//! tabs are parts/pane-tabs' (proposal c49): a tab is its label in upper case in the help role,
//! padded a column at each end, tabs a column apart, in `muted-foreground`; under the pointer and
//! shown in `foreground`, the shown one underlined in the rule's row by `rule-heavy` in the line's
//! `primary`, a column in from each side. A closable tab keeps the `x` a column after its label, in
//! the close's ink (`foreground` on its hover ground under the pointer): a press on it, or Delete
//! or Backspace on the tab, closes it ([`SidePanelEvent::Remove`]). Keyboard focus is the focus
//! ring's bars in `ring` in the column beside each end. When the labels do not fit and every tab
//! has an icon, each tab stands as its icon (its label said in the status line while it has
//! focus); when one has none they keep their labels and the row scrolls sideways to the shown tab.
//! With one tab and `soleTab` title (and neither add nor a menu), the head is the shown tab's
//! label in `foreground`, cut with the ellipsis. At the head's end, before the toggle's room, the
//! add button (`plus`, `onAdd`) and the more button (`ellipsis`, the panel's `menu`) are ghost icon
//! buttons three columns wide, a column apart ([`SidePanelLayout::add`], [`SidePanelLayout::more`]);
//! the app opens the menu ([`SidePanel::menu_rows`]) under the more button. Keyboard focus on one
//! is the focus ring's bars beside it ([`SidePanel::focused_button`]). A left panel
//! ([`PanelSide::Left`]) has its edge at its end: the rule meets it there.
//!
//! The head's end keeps 6 columns (`headEnd`, 48 px) for the shell's panel toggle, which stands in
//! its corner while the panel is a column and open; in the sheet below lg it keeps 1 (`headEndSheet`,
//! 8 px). A tab never runs under the toggle. The sheet over the page below lg keeps the tabs, add
//! and more, as sokkel-ui's side panel keeps its pane tabs there; only the sheet the shell's panel
//! strip raises below md heads the panel with the shown tab's title alone
//! ([`SidePanel::strip_sheet`]), the strip holding the tabs.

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
    /// It closes (`closable`): its close button, Delete or Backspace.
    pub closable: bool,
}

impl PanelTab {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> PanelTab {
        PanelTab {
            id: id.into(),
            label: label.into(),
            icon: None,
            closable: false,
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    /// It closes (`closable`): the close button after its label, Delete or Backspace on it.
    pub fn closable(mut self, on: bool) -> Self {
        self.closable = on;
        self
    }
}

/// The side of the window the panel stands on (`side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelSide {
    /// Its edge at its start; in the shell's panel it keeps room for the toggle.
    #[default]
    Right,
    /// Its edge at its end.
    Left,
}

/// A piece of the head under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanelHit {
    Tab(usize),
    /// A closable tab's close button, by the tab's place.
    Close(usize),
    Add,
    More,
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
    /// The head's pane tabs' words (`paneTabs.add`, `paneTabs.menu`): the add and more buttons'
    /// names, said while they have focus.
    pub tabs: crate::pane_tabs::PaneTabsWords,
}

impl Default for SidePanelWords {
    fn default() -> Self {
        SidePanelWords {
            resize: "Resize the side panel".into(),
            tabs: crate::pane_tabs::PaneTabsWords::default(),
        }
    }
}

impl SidePanelWords {
    /// A word by its message id (`sidePanel.resize`, and the head's `paneTabs.add` and
    /// `paneTabs.menu`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        match id {
            "sidePanel.resize" => Some(&self.resize),
            "paneTabs.add" | "paneTabs.menu" => self.tabs.by_id(id),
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
    /// Close the tab at this place (`onRemove`).
    Remove(usize),
    /// The add button (`onAdd`).
    Add,
    /// The more button: the app opens the panel's menu under it.
    More,
}

/// Where the head put its pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidePanelLayout {
    /// Each tab drawn, by its place.
    pub tabs: Vec<(usize, Rect)>,
    /// The title's row, when the head is a title.
    pub title: Option<Rect>,
    /// The add button, with `onAdd`.
    pub add: Option<Rect>,
    /// The more button, with a menu.
    pub more: Option<Rect>,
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
    hit_hover: Option<SidePanelHit>,
    button_focus: Option<SidePanelHit>,
    sheet: bool,
    strip_sheet: bool,
    words: SidePanelWords,
    add: bool,
    menu: Vec<crate::popup::PopupRow>,
    side: PanelSide,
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
            hit_hover: None,
            button_focus: None,
            sheet: false,
            strip_sheet: false,
            words: SidePanelWords::default(),
            add: false,
            menu: Vec::new(),
            side: PanelSide::Right,
        }
    }

    /// Draws the add button at the head's end (`onAdd`): its press is [`SidePanelEvent::Add`].
    pub fn add_button(mut self, on: bool) -> Self {
        self.add = on;
        self
    }

    /// The panel's menu behind the more button at the head's end (`menu`).
    pub fn menu(mut self, rows: impl IntoIterator<Item = crate::popup::PopupRow>) -> Self {
        self.menu = rows.into_iter().collect();
        self
    }

    /// The panel's menu rows, for the app to open under [`SidePanelLayout::more`].
    pub fn menu_rows(&self) -> &[crate::popup::PopupRow] {
        &self.menu
    }

    /// The side it stands on (`side`).
    pub fn side(mut self, side: PanelSide) -> Self {
        self.side = side;
        self
    }

    /// The piece of the head under the pointer: a tab, a close button, add or more.
    pub fn hit_hovered(mut self, hit: Option<SidePanelHit>) -> Self {
        self.hit_hover = hit;
        if let Some(SidePanelHit::Tab(k)) = hit {
            self.hover = Some(k);
        }
        self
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

    /// Drawn in the shell's sheet below lg: on the sheet's ground, its end keeping a column for
    /// the toggle. Its tabs, add and more stay (side-panel's `cells`, `actions`).
    pub fn sheet(mut self, on: bool) -> Self {
        self.sheet = on;
        self
    }

    /// Drawn in the sheet the shell's panel strip raises below md (patterns/shell `panelStrip`):
    /// the head names the shown tab alone, the strip holding the tabs, without add or more.
    pub fn strip_sheet(mut self, on: bool) -> Self {
        self.strip_sheet = on;
        if on {
            self.sheet = true;
        }
        self
    }

    /// Keyboard focus on the add or the more button: its ring is drawn.
    pub fn focused_button(mut self, hit: Option<SidePanelHit>) -> Self {
        self.button_focus = hit.filter(|h| matches!(h, SidePanelHit::Add | SidePanelHit::More));
        self
    }

    /// Whether the head draws the add button: `onAdd`, outside the panel strip's sheet.
    pub fn has_add(&self) -> bool {
        self.add && !self.strip_sheet
    }

    /// Whether the head draws the more button: a menu, outside the panel strip's sheet.
    pub fn has_more(&self) -> bool {
        !self.menu.is_empty() && !self.strip_sheet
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

    /// Whether the head is a title rather than a row of tabs: one tab with `soleTab` title (and
    /// neither add nor a menu), or the sheet the panel strip raises.
    pub fn titled(&self) -> bool {
        self.strip_sheet || self.tabs.len() == 1 && self.sole_tab == SoleTab::Title && !self.add && self.menu.is_empty()
    }

    /// The columns its end keeps for the shell's panel toggle: 6 on a right panel, 1 in the sheet
    /// and on a left one.
    fn toggle_w(&self) -> u16 {
        if self.sheet || self.side == PanelSide::Left {
            1
        } else {
            6
        }
    }

    fn buttons(&self) -> Vec<SidePanelHit> {
        let mut b = Vec::new();
        if self.has_add() {
            b.push(SidePanelHit::Add);
        }
        if self.has_more() {
            b.push(SidePanelHit::More);
        }
        b
    }

    /// The columns the head's row keeps for its title or tabs in `width`: a column at its start,
    /// and its end's: the toggle's room, and the add and more buttons, three and a column each.
    fn room(&self, width: u16) -> u16 {
        width.saturating_sub(1 + self.toggle_w() + self.buttons().len() as u16 * 4)
    }

    /// Whether each tab stands as its icon in `room` columns: the labels do not fit, and every
    /// tab has one.
    fn as_icons(&self, room: u16) -> bool {
        let labels: u16 = (0..self.tabs.len()).map(|k| self.tab_w(k, false) + 1).sum();
        labels.saturating_sub(1) > room && self.tabs.iter().all(|t| t.icon.is_some())
    }

    fn tab_w(&self, k: usize, icons: bool) -> u16 {
        let t = &self.tabs[k];
        let face = if icons {
            text::width(t.icon.as_deref().unwrap_or(""))
        } else {
            text::width(&t.label.to_uppercase())
        } as u16;
        face + 2 + if t.closable { 2 } else { 0 }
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
        // At the end, before the toggle's room: add and more, a column apart.
        let mut bx = head.right().saturating_sub(self.toggle_w());
        for b in self.buttons().into_iter().rev() {
            bx = bx.saturating_sub(3);
            let r = Rect::new(bx, head.y, 3, 1);
            match b {
                SidePanelHit::Add => out.add = Some(r),
                _ => out.more = Some(r),
            }
            bx = bx.saturating_sub(1);
        }
        // A column at the start; at the end the buttons' and the toggle's room.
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
        match self.hit_piece(area, at)? {
            SidePanelHit::Tab(k) => Some(k),
            _ => None,
        }
    }

    /// The piece of the head at `at`: a tab, a closable tab's close button, add or more.
    pub fn hit_piece(&self, area: Rect, at: Position) -> Option<SidePanelHit> {
        let l = self.layout(area);
        if l.add.is_some_and(|r| r.contains(at)) {
            return Some(SidePanelHit::Add);
        }
        if l.more.is_some_and(|r| r.contains(at)) {
            return Some(SidePanelHit::More);
        }
        let (k, r) = l.tabs.into_iter().find(|(_, r)| r.contains(at))?;
        // The close's `x` and the column after it.
        if self.tabs[k].closable && at.x + 2 >= r.right() {
            return Some(SidePanelHit::Close(k));
        }
        Some(SidePanelHit::Tab(k))
    }

    /// A press on what [`SidePanel::hit_piece`] found.
    pub fn press(&self, hit: SidePanelHit) -> SidePanelEvent {
        match hit {
            SidePanelHit::Tab(k) => SidePanelEvent::Show(k),
            SidePanelHit::Close(k) => SidePanelEvent::Remove(k),
            SidePanelHit::Add => SidePanelEvent::Add,
            SidePanelHit::More => SidePanelEvent::More,
        }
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
            Key::Delete | Key::Backspace if self.tabs.get(at).is_some_and(|t| t.closable) => SidePanelEvent::Remove(at),
            _ => SidePanelEvent::Ignored,
        }
    }

    /// What the status line says while the add or the more button has focus: its name.
    pub fn button_tip(&self, hit: SidePanelHit) -> Option<String> {
        match hit {
            SidePanelHit::Add => Some(self.words.tabs.add.clone()),
            SidePanelHit::More => Some(self.words.tabs.menu.clone()),
            _ => None,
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
        let mut line: Option<Rect> = None;
        for (k, r) in &l.tabs {
            let shown = *k == self.active;
            let state = if shown {
                "selected"
            } else if self.hover == Some(*k) {
                "hover"
            } else {
                "rest"
            };
            let key = format!("{state}.tab");
            let ti = self
                .paint(&key, "ink")
                .unwrap_or_else(|| look.color("muted-foreground"));
            buf.set_style(*r, Style::new().bg(t(ground)));
            let tab = &self.tabs[*k];
            let words = if icons {
                tab.icon.clone().unwrap_or_default()
            } else {
                tab.label.to_uppercase()
            };
            buf.set_string(r.x + 1, r.y, &words, TextRole::Help.style(look).fg(t(ti)).bg(t(ground)));
            if tab.closable {
                let lit = self.hit_hover == Some(SidePanelHit::Close(*k));
                let ckey = format!("pane-tabs.base.{}.close", if lit { "hover" } else { "rest" });
                let ci = look.paint(&ckey, "ink").unwrap_or(ti);
                let cg = if lit {
                    look.paint(&ckey, "ground").unwrap_or(ground)
                } else {
                    ground
                };
                buf.set_string(r.right() - 2, r.y, glyphs.close, Style::new().fg(t(ci)).bg(t(cg)));
            }
            if shown {
                line = Some(*r);
            }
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
        // The add and more buttons: ghost icon buttons, their glyphs in the quiet ink at rest.
        for (hit, r, glyph, piece) in [
            (SidePanelHit::Add, l.add, glyphs.plus, "add"),
            (SidePanelHit::More, l.more, glyphs.more, "more"),
        ] {
            let Some(r) = r else { continue };
            let lit = self.hit_hover == Some(hit);
            ratatui::widgets::Widget::render(
                crate::button::Button::icon(look, glyph, piece)
                    .variant(crate::button::ButtonVariant::Ghost)
                    .size(crate::button::ButtonSize::Xs)
                    .hovered(lit)
                    .focused(self.button_focus == Some(hit)),
                r,
                buf,
            );
            if !lit {
                let i = look
                    .paint(&format!("pane-tabs.base.rest.{piece}"), "ink")
                    .unwrap_or_else(|| look.color("muted-foreground"));
                for x in r.x..r.right() {
                    buf[(x, r.y)].set_fg(t(i));
                }
            }
        }
        // The rule under the head, meeting the edge in a tee.
        let rule = self
            .paint("rest.panel", "edge")
            .unwrap_or_else(|| look.color("border-strong"));
        let boxes = look.box_glyphs("radius-surface");
        let y = area.y + 1;
        for x in area.x..area.right() {
            buf[(x, y)].set_symbol(boxes.across).set_fg(t(rule)).set_bg(t(ground));
        }
        // The shown tab's line in the rule's row, a column in from each side.
        if let Some(r) = line {
            let li = look
                .paint("pane-tabs.base.rest.line", "ground")
                .unwrap_or_else(|| look.color("primary"));
            for x in r.x + 1..r.right().saturating_sub(1) {
                buf[(x, y)].set_symbol(glyphs.heavy_rule).set_fg(t(li));
            }
        }
        match self.side {
            PanelSide::Right if edge && area.x > buf.area.x => {
                buf[(area.x - 1, y)].set_symbol(boxes.tee_start).set_fg(t(rule));
            }
            PanelSide::Left if edge && area.right() < buf.area.right() => {
                buf[(area.right(), y)].set_symbol(boxes.tee_end).set_fg(t(rule));
            }
            _ => {}
        }
    }
}

/// The side panel's tabs as a strip at the foot of the window, below md (patterns/shell
/// `panelStrip`; sokkel-ui `PanelTabStrip`): a press on a tab raises the panel as a sheet on that
/// tab, another tab switches the sheet to it, the open tab lowers it. While the sheet is down no
/// tab is chosen.
///
/// In cells (patterns/shell `cells.pieces.panelStrip`): the strip's top border is a rule row of
/// the box glyphs' across, on its ground, both `side-panel.base.rest.panel` (its `edge` the rule);
/// then the tabs, sharing the row's width less a column at each end (`padX`), a column apart
/// (`gap`). A tab with an icon is two rows, its icon over its label in the help role; with none,
/// one row of labels in the label role. The 56 px (`spacing-shell-tabs`) is the rows the tabs
/// need, as a bar's height is. Each tab `side-panel.base.<state>.tab`: rest in `muted-foreground`,
/// hover on its flat ground, the open tab selected whether hovered or not; keyboard focus the
/// focus ring's bars in `ring` in the column beside each end, on each of its rows.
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
            .paint("rest.panel", "edge")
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
            let role = if r.height > 1 { TextRole::Help } else { TextRole::Label };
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
