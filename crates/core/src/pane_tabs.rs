//! PaneTabs, from sokkel-design `parts/pane-tabs`.
//!
//! A pane's own tab strip, for any side of a workspace: the tabs in small capitals, the shown one
//! in the foreground over a line in the primary ink, then at the strip's end the shown tab's
//! actions, an add button, a more button with the pane's menu, and room for the app's own end
//! controls. It holds no content: the app draws the shown tab's content in
//! [`PaneTabsLayout::content`] (the panel), labelled by the shown tab.
//!
//! The spec has no `cells` note yet; this is sokkel-tui's reading (proposal c49):
//!
//! - **The strip.** Two rows at `xs`, `sm` and `md` alike (28 to 36 px is one row): the tabs' row,
//!   then a row of `rule` in the strip's rule color. It sets no ground: it stands on the pane's.
//!   A column in at its start and its end (4 px).
//! - **A tab.** A column of padding at each end (6 to 10 px), its label in upper case in the help
//!   role (450 is not bold in a cell; the wide tracking has no cell form), then a column and its
//!   count in the tab's own ink (70 percent has no cell form). Tabs a column apart (2 px). Rest in
//!   `muted-foreground`, hover and the shown tab in `foreground`, a disabled tab in `faint`.
//! - **The line.** Under the shown tab, in the rule's row: `rule-heavy` in the line's primary, a
//!   column in from each side of the tab (6 px), so it spans the tab's words.
//! - **Close.** A closable tab keeps three columns at its end (24 px): a column, the `x` in the
//!   close ink, its end column. Out of the tab order; Delete or Backspace on the tab closes it, and
//!   so does a middle click on it where the terminal reports one ([`PointerKind::MiddlePress`];
//!   proposal c79), as on the web.
//! - **Focus.** The ring is inset (`inset all`): `focus-ring-start` and `focus-ring-end` in `ring`
//!   in the tab's own end columns, its padding; without color the tab in reverse video.
//! - **As icons.** Where the labels do not fit and every tab has an icon, each tab is its icon
//!   (its count beside it), its label said in the status line while it has focus or the pointer
//!   is on it; otherwise the tabs keep their labels and scroll sideways to the shown or focused
//!   tab, with no scroll bar.
//! - **The end.** A column apart, the shown tab's actions, add (`plus`) and more (`ellipsis`) as
//!   ghost icon buttons (`xs` at `xs` and `sm`, `sm` at `md`: three columns either way), then the
//!   columns the app keeps for its own controls ([`PaneTabs::end`]). The menus are
//!   parts/dropdown-menu, down from a side pane and up from a bottom one, at the strip's start on
//!   a left pane and its end otherwise.
//! - **Tooltips.** No floating box: the status line says a disabled tab's hint, an icon tab's
//!   label, the close button's words (principle 23).
//! - **renderTab** (proposal c80). What the web's wrapper gives a tab, a terminal gives as the
//!   tab's cells and its pointer: [`PaneTabs::render_with`] hands each tab drawn and its cells to
//!   the app, which may draw over them (a carried tab's mark), and a drag that starts on a tab is
//!   handed out as [`PaneEvent::Carry`] while it moves and [`PaneEvent::Drop`] where it is let go,
//!   for the app to make the drag of (a dock layout's tab carried to another pane). The strip
//!   keeps the drag ([`PaneTabsState::carrying`]): the app sends it the pointer until the release,
//!   wherever the pointer is.

use crate::button::{Button, ButtonSize, ButtonVariant, Tip};
use crate::keys::{Held, Key, KeyPress, Pointer, PointerKind};
use crate::look::{Depth, Look, Rgba};
use crate::menu::{DropdownMenu, MenuEvent, MenuState};
use crate::popup::{MenuAlign, PopupRow};
use crate::text::{self, TextRole};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{StatefulWidget, Widget};

/// A button the app gives a tab, at the strip's end while the tab is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneAction {
    pub icon: String,
    pub label: String,
}

impl PaneAction {
    pub fn new(icon: impl Into<String>, label: impl Into<String>) -> PaneAction {
        PaneAction {
            icon: icon.into(),
            label: label.into(),
        }
    }
}

/// One tab of the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneTab {
    pub id: String,
    pub label: String,
    /// The glyph the tab stands as when the labels do not fit.
    pub icon: Option<String>,
    pub closable: bool,
    pub count: Option<u64>,
    /// Shows, takes focus, and cannot be shown.
    pub disabled: bool,
    /// Said while the tab has focus: why it is disabled, or more about it.
    pub hint: Option<String>,
    pub actions: Vec<PaneAction>,
}

impl PaneTab {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> PaneTab {
        PaneTab {
            id: id.into(),
            label: label.into(),
            icon: None,
            closable: false,
            count: None,
            disabled: false,
            hint: None,
            actions: Vec::new(),
        }
    }

    pub fn icon(mut self, glyph: impl Into<String>) -> Self {
        self.icon = Some(glyph.into());
        self
    }

    pub fn closable(mut self, on: bool) -> Self {
        self.closable = on;
        self
    }

    pub fn count(mut self, count: u64) -> Self {
        self.count = Some(count);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    pub fn action(mut self, action: PaneAction) -> Self {
        self.actions.push(action);
        self
    }
}

/// Which side of the workspace the pane stands on: where its menus open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaneSide {
    #[default]
    Left,
    Right,
    Bottom,
}

/// The strip's step on the size scale. One row at each in cells; it picks the end's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaneSize {
    Xs,
    Sm,
    #[default]
    Md,
}

/// The words pane tabs say, with the spec's English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneTabsWords {
    pub add: String,
    pub menu: String,
    /// `{label}` is the tab's label.
    pub close: String,
}

impl Default for PaneTabsWords {
    fn default() -> PaneTabsWords {
        PaneTabsWords {
            add: "Add a tab".into(),
            menu: "More actions".into(),
            close: "Close {label}".into(),
        }
    }
}

impl PaneTabsWords {
    /// A word by its message id's key (`paneTabs.add` is `add`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id.strip_prefix("paneTabs.").unwrap_or(id) {
            "add" => &self.add,
            "menu" => &self.menu,
            "close" => &self.close,
            _ => return None,
        })
    }

    /// The close button's words for a tab labelled `label`.
    pub fn close(&self, label: &str) -> String {
        self.close.replace("{label}", label)
    }
}

/// Which of the strip's stops has focus. The tabs are one stop: the arrows move among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaneFocus {
    #[default]
    None,
    Tab(usize),
    /// The shown tab's action, by its place.
    Action(usize),
    Add,
    More,
}

/// A piece of the strip under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneHit {
    Tab(usize),
    Close(usize),
    Action(usize),
    Add,
    More,
}

/// What a key or a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneEvent {
    /// Not the strip's; Tab past its last stop is one.
    Ignored,
    Moved,
    Hovered,
    /// Show the tab at this place (`onValueChange`).
    Show(usize),
    /// Close the tab at this place (`onRemove`).
    Remove(usize),
    /// The add button, with no add menu (`onAdd`).
    Add,
    /// The shown tab's action: the tab's place, the action's place.
    Action(usize, usize),
    /// A row of the add menu, by its place.
    AddMenu(usize),
    /// A row of the pane's menu, by its place.
    MenuAction(usize),
    MenuOpened,
    MenuClosed,
    /// A tab carried by the pointer (a drag that started on it), by its place, where the pointer
    /// is now: the app's drag, as the web's renderTab wraps a tab to make it one.
    Carry(usize, ratatui::layout::Position),
    /// The carried tab let go of, where the pointer is: the app's drop.
    Drop(usize, ratatui::layout::Position),
}

/// Which menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Add,
    More,
}

/// The focus, the pointer and the open menu: what lives between frames.
#[derive(Debug, Clone, Default)]
pub struct PaneTabsState {
    pub focus: PaneFocus,
    pub hover: Option<PaneHit>,
    pub menu: MenuState,
    open: Option<Open>,
    areas: Vec<(PaneHit, Rect)>,
    /// The tab the main button went down on, and whether it has been dragged since.
    pressed: Option<Held<usize>>,
}

impl PaneTabsState {
    pub fn new() -> PaneTabsState {
        PaneTabsState::default()
    }

    pub fn focused(mut self, focus: PaneFocus) -> PaneTabsState {
        self.focus = focus;
        self
    }

    pub fn hovered(mut self, hit: Option<PaneHit>) -> PaneTabsState {
        self.hover = hit;
        self
    }

    /// Where each piece was drawn last frame.
    pub fn areas(&self) -> &[(PaneHit, Rect)] {
        &self.areas
    }

    /// The tab a drag carries, by its place: the app sends the strip the pointer until the
    /// release, wherever it is.
    pub fn carrying(&self) -> Option<usize> {
        self.pressed.filter(|h| h.dragged).map(|h| h.on)
    }

    /// The tab the main button is down on, dragged or not: the app sends the strip the pointer
    /// until the release.
    pub fn pressing(&self) -> Option<usize> {
        self.pressed.map(|h| h.on)
    }

    /// Let go of the press without a drop (Escape while a tab is carried).
    pub fn let_go(&mut self) {
        self.pressed = None;
    }

    fn area_of(&self, hit: PaneHit) -> Option<Rect> {
        self.areas.iter().find(|(h, _)| *h == hit).map(|&(_, r)| r)
    }
}

/// Where the strip's pieces land.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaneTabsLayout {
    /// Each tab drawn, by its place.
    pub tabs: Vec<(usize, Rect)>,
    /// Whether the tabs stand as their icons.
    pub icons: bool,
    /// The end's buttons, from its start.
    pub buttons: Vec<(PaneHit, Rect)>,
    /// The columns kept for the app's end controls.
    pub end: Rect,
    /// The panel: the rows under the strip.
    pub content: Rect,
}

/// A pane's tab strip. Build it each frame with the shown tab; draw it with its
/// [`PaneTabsState`], the app's panel in [`PaneTabsLayout::content`], and its menu last.
#[derive(Debug, Clone)]
pub struct PaneTabs<'a> {
    look: &'a Look,
    tabs: Vec<PaneTab>,
    shown: usize,
    side: PaneSide,
    size: PaneSize,
    add: bool,
    add_menu: Vec<PopupRow>,
    menu: Vec<PopupRow>,
    removable: bool,
    end: u16,
    words: PaneTabsWords,
}

impl<'a> PaneTabs<'a> {
    pub fn new(look: &'a Look, tabs: impl IntoIterator<Item = PaneTab>) -> PaneTabs<'a> {
        PaneTabs {
            look,
            tabs: tabs.into_iter().collect(),
            shown: 0,
            side: PaneSide::Left,
            size: PaneSize::Md,
            add: false,
            add_menu: Vec::new(),
            menu: Vec::new(),
            removable: false,
            end: 0,
            words: PaneTabsWords::default(),
        }
    }

    /// The shown tab, by its id (`value`); the first when none is given or it is not there.
    pub fn value(mut self, id: Option<&str>) -> Self {
        self.shown = id.and_then(|id| self.tabs.iter().position(|t| t.id == id)).unwrap_or(0);
        self
    }

    pub fn side(mut self, side: PaneSide) -> Self {
        self.side = side;
        self
    }

    pub fn size(mut self, size: PaneSize) -> Self {
        self.size = size;
        self
    }

    /// Draws the add button (`onAdd`): its press is [`PaneEvent::Add`].
    pub fn add_button(mut self, on: bool) -> Self {
        self.add = on;
        self
    }

    /// The add button opens these rows (`addMenu`) in place of [`PaneEvent::Add`].
    pub fn add_menu(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.add_menu = rows.into_iter().collect();
        self.add = true;
        self
    }

    /// The pane's menu behind the more button; no more button without it.
    pub fn menu(mut self, rows: impl IntoIterator<Item = PopupRow>) -> Self {
        self.menu = rows.into_iter().collect();
        self
    }

    /// Closable tabs can be closed (`onRemove`): their close button, Delete and Backspace.
    pub fn removable(mut self, on: bool) -> Self {
        self.removable = on;
        self
    }

    /// Columns kept at the strip's end for the app's own controls (`end`), drawn by the app in
    /// [`PaneTabsLayout::end`].
    pub fn end(mut self, cols: u16) -> Self {
        self.end = cols;
        self
    }

    pub fn words(mut self, words: PaneTabsWords) -> Self {
        self.words = words;
        self
    }

    pub fn tabs(&self) -> &[PaneTab] {
        &self.tabs
    }

    /// The shown tab, by its place.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// The rows the strip takes: its tabs' row and its rule.
    pub fn height() -> u16 {
        2
    }

    fn closes(&self, k: usize) -> bool {
        self.removable && self.tabs.get(k).is_some_and(|t| t.closable)
    }

    fn count_w(&self, k: usize) -> u16 {
        self.tabs[k]
            .count
            .map_or(0, |c| text::width(&crate::chat::thousands(c)) as u16 + 1)
    }

    fn tab_w(&self, k: usize, icons: bool) -> u16 {
        let t = &self.tabs[k];
        let face = if icons {
            text::width(t.icon.as_deref().unwrap_or(""))
        } else {
            text::width(&t.label.to_uppercase())
        } as u16;
        let close = if self.closes(k) { 2 } else { 0 };
        1 + face + self.count_w(k) + close + 1
    }

    fn button_size(&self) -> ButtonSize {
        match self.size {
            PaneSize::Md => ButtonSize::Sm,
            _ => ButtonSize::Xs,
        }
    }

    fn end_buttons(&self) -> Vec<PaneHit> {
        let actions = self.tabs.get(self.shown).map_or(0, |t| t.actions.len());
        let mut out: Vec<PaneHit> = (0..actions).map(PaneHit::Action).collect();
        if self.add {
            out.push(PaneHit::Add);
        }
        if !self.menu.is_empty() {
            out.push(PaneHit::More);
        }
        out
    }

    fn button<'s>(&'s self, hit: PaneHit, state: &PaneTabsState) -> Option<Button<'s>> {
        let glyphs = self.look.glyphs();
        let (glyph, label, open) = match hit {
            PaneHit::Action(j) => {
                let a = self.tabs.get(self.shown)?.actions.get(j)?;
                (a.icon.as_str(), a.label.clone(), None)
            }
            PaneHit::Add => (
                glyphs.plus,
                self.words.add.clone(),
                (!self.add_menu.is_empty()).then_some(state.open == Some(Open::Add) && state.menu.open),
            ),
            PaneHit::More => (
                glyphs.more,
                self.words.menu.clone(),
                Some(state.open == Some(Open::More) && state.menu.open),
            ),
            _ => return None,
        };
        let focus = match hit {
            PaneHit::Action(j) => PaneFocus::Action(j),
            PaneHit::Add => PaneFocus::Add,
            _ => PaneFocus::More,
        };
        let mut b = Button::icon(self.look, glyph, label)
            .variant(ButtonVariant::Ghost)
            .size(self.button_size())
            .focused(state.focus == focus)
            .hovered(state.hover == Some(hit));
        if let Some(open) = open {
            b = b.opens_menu(open);
        }
        Some(b)
    }

    /// Where its pieces land in `area`.
    pub fn layout(&self, area: Rect, focus: PaneFocus) -> PaneTabsLayout {
        let content = Rect {
            y: area.y + Self::height().min(area.height),
            height: area.height.saturating_sub(Self::height()),
            ..area
        };
        let mut out = PaneTabsLayout {
            content,
            ..PaneTabsLayout::default()
        };
        if area.height == 0 || area.width < 4 {
            return out;
        }
        let y = area.y;
        // From the end: a column in, the app's controls, then the buttons a column apart.
        let mut right = area.right().saturating_sub(1);
        if self.end > 0 {
            let x = right.saturating_sub(self.end).max(area.x);
            out.end = Rect::new(x, y, right - x, 1);
            right = x.saturating_sub(1);
        }
        let buttons = self.end_buttons();
        let mut placed = Vec::new();
        for hit in buttons.iter().rev() {
            let w = 3;
            if right < area.x + 1 + w + 4 {
                break;
            }
            let r = Rect::new(right - w, y, w, 1);
            placed.push((*hit, r));
            right = r.x.saturating_sub(1);
        }
        placed.reverse();
        out.buttons = placed;
        if self.tabs.is_empty() {
            return out;
        }
        let x0 = area.x + 1;
        let room = right.saturating_sub(x0);
        let labels: u16 = (0..self.tabs.len()).map(|k| self.tab_w(k, false) + 1).sum();
        let icons = labels.saturating_sub(1) > room && self.tabs.iter().all(|t| t.icon.is_some());
        out.icons = icons;
        let widths: Vec<u16> = (0..self.tabs.len()).map(|k| self.tab_w(k, icons)).collect();
        // Scrolled sideways so the focused tab, else the shown one, is in view.
        let keep = match focus {
            PaneFocus::Tab(k) => k,
            _ => self.shown,
        }
        .min(self.tabs.len() - 1);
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
            out.tabs.push((k, Rect::new(x, y, w, 1)));
            x += w + 1;
        }
        out
    }

    /// The stops Tab makes: the tabs as one (entered at the shown tab), then the end's buttons.
    pub fn stops(&self) -> Vec<PaneFocus> {
        let mut out = Vec::new();
        if !self.tabs.is_empty() {
            out.push(PaneFocus::Tab(self.shown));
        }
        for hit in self.end_buttons() {
            out.push(match hit {
                PaneHit::Action(j) => PaneFocus::Action(j),
                PaneHit::Add => PaneFocus::Add,
                _ => PaneFocus::More,
            });
        }
        out
    }

    /// Whether the tabs stand as their icons in a strip `width` columns wide.
    fn icons_at(&self, width: u16) -> bool {
        self.layout(Rect::new(0, 0, width, 2), PaneFocus::None).icons
    }

    /// What the status line says, for a strip `width` columns wide: under the pointer, the close
    /// button's words or an icon tab's label; on focus, a tab's hint (else its label, standing as
    /// its icon) or a button's tip.
    pub fn tip(&self, state: &PaneTabsState, width: u16) -> Option<Tip> {
        let icons = self.icons_at(width);
        let of_tab = |k: usize| -> Option<Tip> {
            let t = self.tabs.get(k)?;
            let words = match (&t.hint, icons) {
                (Some(h), true) => format!("{}: {h}", t.label),
                (Some(h), false) => h.clone(),
                (None, true) => t.label.clone(),
                (None, false) => return None,
            };
            Some(Tip { words, shortcut: None })
        };
        if let Some(hit) = state.hover {
            match hit {
                PaneHit::Close(k) => {
                    return self.tabs.get(k).map(|t| Tip {
                        words: self.words.close(&t.label),
                        shortcut: Some("Delete".into()),
                    });
                }
                PaneHit::Tab(k) if state.focus == PaneFocus::None => return of_tab(k),
                _ => {}
            }
        }
        match state.focus {
            PaneFocus::Tab(k) => of_tab(k),
            PaneFocus::Action(j) => self.button(PaneHit::Action(j), state)?.tip(),
            PaneFocus::Add => self.button(PaneHit::Add, state)?.tip(),
            PaneFocus::More => self.button(PaneHit::More, state)?.tip(),
            PaneFocus::None => None,
        }
    }

    fn dropdown(&self, which: Open) -> DropdownMenu<'a> {
        let rows = match which {
            Open::Add => self.add_menu.clone(),
            Open::More => self.menu.clone(),
        };
        let align = match self.side {
            PaneSide::Left => MenuAlign::Start,
            _ => MenuAlign::End,
        };
        DropdownMenu::new(self.look, rows)
            .align(align)
            .min_width(crate::cells::cols(192.0))
    }

    /// The window a menu opens in: down from a side pane, up from a bottom one (the window cut at
    /// the button's foot, so it has no room below).
    fn menu_window(&self, window: Rect, anchor: Rect) -> Rect {
        match self.side {
            PaneSide::Bottom => Rect {
                height: anchor.bottom().saturating_sub(window.y),
                ..window
            },
            _ => window,
        }
    }

    /// The menu's anchor: the strip's start on a left pane, the button otherwise.
    fn anchor(&self, state: &PaneTabsState, which: Open) -> Option<Rect> {
        let button = state.area_of(match which {
            Open::Add => PaneHit::Add,
            Open::More => PaneHit::More,
        })?;
        Some(button)
    }

    fn said(&self, which: Open, ev: MenuEvent, state: &mut PaneTabsState) -> PaneEvent {
        match ev {
            MenuEvent::Opened => PaneEvent::MenuOpened,
            MenuEvent::Closed => {
                state.open = None;
                PaneEvent::MenuClosed
            }
            MenuEvent::Action(k, _) => {
                if !state.menu.open {
                    state.open = None;
                }
                match which {
                    Open::Add => PaneEvent::AddMenu(k),
                    Open::More => PaneEvent::MenuAction(k),
                }
            }
            MenuEvent::Moved => PaneEvent::Moved,
            MenuEvent::Ignored => PaneEvent::Ignored,
        }
    }

    fn press(&self, state: &mut PaneTabsState, hit: PaneHit) -> PaneEvent {
        match hit {
            PaneHit::Tab(k) => match self.tabs.get(k) {
                Some(t) if !t.disabled => PaneEvent::Show(k),
                _ => PaneEvent::Ignored,
            },
            PaneHit::Close(k) if self.closes(k) => PaneEvent::Remove(k),
            PaneHit::Close(_) => PaneEvent::Ignored,
            PaneHit::Action(j) => PaneEvent::Action(self.shown, j),
            PaneHit::Add if self.add_menu.is_empty() => PaneEvent::Add,
            PaneHit::Add | PaneHit::More => {
                let which = if hit == PaneHit::Add { Open::Add } else { Open::More };
                state.open = Some(which);
                let ev = self.dropdown(which).handle(&mut state.menu, KeyPress::new(Key::Enter));
                self.said(which, ev, state)
            }
        }
    }

    /// Answer a key: the open menu's first, else the focused stop's. On a tab, Left and Right
    /// move focus to the tab before or after, wrapping, Home and End to the first or the last,
    /// without showing it; Enter or Space shows it; Delete or Backspace closes a closable one.
    pub fn handle(&self, state: &mut PaneTabsState, key: KeyPress) -> PaneEvent {
        if key.alt || key.ctrl {
            return PaneEvent::Ignored;
        }
        if state.menu.open
            && let Some(which) = state.open
        {
            let ev = self.dropdown(which).handle(&mut state.menu, key);
            return self.said(which, ev, state);
        }
        let stops = self.stops();
        let at = stops.iter().position(|&s| match (s, state.focus) {
            (PaneFocus::Tab(_), PaneFocus::Tab(_)) => true,
            (a, b) => a == b,
        });
        let n = self.tabs.len();
        match (key.key, state.focus) {
            (Key::Tab, _) => match at {
                Some(k) if k + 1 < stops.len() => {
                    state.focus = stops[k + 1];
                    PaneEvent::Moved
                }
                _ => PaneEvent::Ignored,
            },
            (Key::BackTab, _) => match at {
                Some(k) if k > 0 => {
                    state.focus = stops[k - 1];
                    PaneEvent::Moved
                }
                _ => PaneEvent::Ignored,
            },
            (Key::Left, PaneFocus::Tab(k)) if n > 0 => {
                state.focus = PaneFocus::Tab((k + n - 1) % n);
                PaneEvent::Moved
            }
            (Key::Right, PaneFocus::Tab(k)) if n > 0 => {
                state.focus = PaneFocus::Tab((k + 1) % n);
                PaneEvent::Moved
            }
            (Key::Home, PaneFocus::Tab(_)) if n > 0 => {
                state.focus = PaneFocus::Tab(0);
                PaneEvent::Moved
            }
            (Key::End, PaneFocus::Tab(_)) if n > 0 => {
                state.focus = PaneFocus::Tab(n - 1);
                PaneEvent::Moved
            }
            (Key::Delete | Key::Backspace, PaneFocus::Tab(k)) if self.closes(k) => PaneEvent::Remove(k),
            (_, PaneFocus::Tab(k)) if key.is_press() => self.press(state, PaneHit::Tab(k)),
            (_, PaneFocus::Action(j)) if key.is_press() => self.press(state, PaneHit::Action(j)),
            (_, PaneFocus::Add) if key.is_press() => self.press(state, PaneHit::Add),
            (_, PaneFocus::More) if key.is_press() => self.press(state, PaneHit::More),
            _ => PaneEvent::Ignored,
        }
    }

    /// A pointer event, the strip drawn last frame in a window of `window`: the open menu's
    /// first; a press on a tab shows it, on its close button closes it, on a button presses it.
    pub fn pointer(&self, state: &mut PaneTabsState, window: Rect, p: Pointer) -> PaneEvent {
        if state.menu.open
            && let Some(which) = state.open
            && let Some(anchor) = self.anchor(state, which)
        {
            let win = self.menu_window(window, anchor);
            let ev = self.dropdown(which).pointer(&mut state.menu, win, anchor, p);
            return self.said(which, ev, state);
        }
        // A drag that started on a tab carries it until the main button comes up, wherever the
        // pointer goes.
        if let Some(mut held) = state.pressed {
            match p.kind {
                PointerKind::Drag => {
                    if !held.drag(&p) {
                        return PaneEvent::Ignored;
                    }
                    state.pressed = Some(held);
                    return PaneEvent::Carry(held.on, p.at);
                }
                PointerKind::Release => {
                    state.pressed = None;
                    return if held.dragged {
                        PaneEvent::Drop(held.on, p.at)
                    } else {
                        PaneEvent::Ignored
                    };
                }
                _ => {}
            }
        }
        // The close button stands over its tab's end: it is found first.
        let mut under = state
            .areas
            .iter()
            .find(|(h, r)| matches!(h, PaneHit::Close(_)) && r.contains(p.at))
            .map(|&(h, _)| h);
        if under.is_none() {
            under = state.areas.iter().find(|(_, r)| r.contains(p.at)).map(|&(h, _)| h);
        }
        match p.kind {
            PointerKind::Move if under != state.hover => {
                state.hover = under;
                PaneEvent::Hovered
            }
            // A middle click on a closable tab, or on its close button, closes it.
            PointerKind::MiddlePress => match under {
                Some(PaneHit::Tab(k) | PaneHit::Close(k)) if self.closes(k) => PaneEvent::Remove(k),
                _ => PaneEvent::Ignored,
            },
            PointerKind::Press => match under {
                Some(hit) => {
                    if let PaneHit::Tab(k) = hit {
                        state.pressed = Some(Held::new(k, &p));
                    }
                    state.focus = match hit {
                        PaneHit::Tab(k) | PaneHit::Close(k) => PaneFocus::Tab(k),
                        PaneHit::Action(j) => PaneFocus::Action(j),
                        PaneHit::Add => PaneFocus::Add,
                        PaneHit::More => PaneFocus::More,
                    };
                    self.press(state, hit)
                }
                None => PaneEvent::Ignored,
            },
            _ => PaneEvent::Ignored,
        }
    }

    /// Draw the strip, then hand each tab drawn and its cells to `tab` (`renderTab`), which may
    /// draw over them: a carried tab's mark, a drop's place. The tabs' places are the layout's.
    pub fn render_with(
        &self,
        area: Rect,
        buf: &mut Buffer,
        state: &mut PaneTabsState,
        mut tab: impl FnMut(&PaneTab, Rect, &mut Buffer),
    ) {
        StatefulWidget::render(self, area, buf, state);
        let drawn: Vec<(usize, Rect)> = state
            .areas
            .iter()
            .filter_map(|&(h, r)| match h {
                PaneHit::Tab(k) => Some((k, r)),
                _ => None,
            })
            .collect();
        for (k, r) in drawn {
            if let Some(t) = self.tabs.get(k) {
                tab(t, r, buf);
            }
        }
    }

    /// The open menu, while it is open: draw it after everything else.
    pub fn render_menu(&self, window: Rect, buf: &mut Buffer, state: &PaneTabsState) {
        if let (true, Some(which)) = (state.menu.open, state.open)
            && let Some(anchor) = self.anchor(state, which)
        {
            let win = self.menu_window(window, anchor);
            self.dropdown(which).render(win, anchor, buf, &state.menu);
        }
    }

    fn ink(&self, key: &str, fallback: &str) -> Rgba {
        self.look
            .paint(&format!("pane-tabs.base.{key}"), "ink")
            .unwrap_or_else(|| self.look.color(fallback))
    }
}

impl StatefulWidget for &PaneTabs<'_> {
    type State = PaneTabsState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut PaneTabsState) {
        let area = area.intersection(buf.area);
        state.areas.clear();
        if area.width < 4 || area.height < 2 {
            return;
        }
        let look = self.look;
        let glyphs = look.glyphs();
        let t = |c: Rgba| look.terminal(c);
        let bare = look.depth() == Depth::None;
        let l = self.layout(area, state.focus);
        let y = area.y;

        // The rule under the strip.
        let rule = look
            .paint("pane-tabs.base.rest.strip", "rule")
            .unwrap_or_else(|| look.color("border"));
        for x in area.left()..area.right() {
            buf[(x, y + 1)].set_symbol(glyphs.rule).set_fg(t(rule));
        }

        let ring = look
            .ring("pane-tabs.base.focus.tab", "outline")
            .unwrap_or_else(|| look.color("ring"));
        let line = look
            .paint("pane-tabs.base.rest.line", "ground")
            .unwrap_or_else(|| look.color("primary"));
        for &(k, r) in &l.tabs {
            let tab = &self.tabs[k];
            let state_key = if tab.disabled {
                "disabled"
            } else if k == self.shown {
                "selected"
            } else if state.hover == Some(PaneHit::Tab(k)) {
                "hover"
            } else {
                "rest"
            };
            let ink = self.ink(&format!("{state_key}.tab"), "muted-foreground");
            let style = TextRole::Help.style(look).fg(t(ink));
            let mut x = r.x + 1;
            let face = if l.icons {
                tab.icon.clone().unwrap_or_default()
            } else {
                tab.label.to_uppercase()
            };
            buf.set_string(x, y, &face, style);
            x += text::width(&face) as u16;
            if let Some(c) = tab.count {
                let n = crate::chat::thousands(c);
                buf.set_string(x + 1, y, &n, Style::new().fg(t(ink)));
                x += 1 + text::width(&n) as u16;
            }
            state.areas.push((PaneHit::Tab(k), r));
            if self.closes(k) {
                let hovered = state.hover == Some(PaneHit::Close(k));
                let key = if hovered { "hover.close" } else { "rest.close" };
                let ci = self.ink(key, "muted-foreground");
                let mut st = Style::new().fg(t(ci));
                if hovered && let Some(g) = look.paint("pane-tabs.base.hover.close", "ground") {
                    st = st.bg(t(g));
                }
                buf.set_string(x + 1, y, glyphs.close, st);
                state.areas.push((PaneHit::Close(k), Rect::new(x + 1, y, 1, 1)));
            }
            // The line under the shown tab, a column in from each side.
            if k == self.shown && r.width > 2 {
                for lx in r.x + 1..r.right() - 1 {
                    buf[(lx, y + 1)].set_symbol(glyphs.heavy_rule).set_fg(t(line));
                }
            }
            // Focus: the ring inset, in the tab's own end columns.
            if state.focus == PaneFocus::Tab(k) {
                if bare {
                    for cx in r.left()..r.right() {
                        buf[(cx, y)].modifier.insert(Modifier::REVERSED);
                    }
                } else {
                    let rs = Style::new().fg(t(ring));
                    buf[(r.x, y)].set_symbol(glyphs.ring_start).set_style(rs);
                    buf[(r.right() - 1, y)].set_symbol(glyphs.ring_end).set_style(rs);
                }
            }
        }

        for &(hit, r) in &l.buttons {
            if let Some(b) = self.button(hit, state) {
                b.render(r, buf);
                state.areas.push((hit, r));
            }
        }
    }
}
