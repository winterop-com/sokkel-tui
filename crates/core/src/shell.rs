//! The shell, from sokkel-design `patterns/shell`: where the frame's parts go.
//!
//! The rail runs the window's full height at its start, its head as tall as the top bar and its
//! foot cell level with the status line, so head and bar, foot cell and status line read as one
//! strip each across the window. The status line is optional: an app gives one only when it
//! reports live state, and a frame with none draws no foot row, the rail's foot cell at the rail's
//! own foot and the content reaching the window's bottom edge. A focused control's tip, which a
//! terminal says in the status line (principle 23), is then said over the content's foot rows
//! while it lasts ([`Shell::render_tip`]), the page not moved (proposal c117). Below md (90 columns) the rail is a drawer over the content from
//! the start, drawn expanded. The page sits in the content at the page inset, a blank row on top at
//! regular (the pattern's `cells` note).
//!
//! `railMode` ([`Shell::rail_mode`], [`RailMode`]) narrows the rail to its icons whatever the app
//! holds (its mark still widens it for the reader until the mode changes), hides it behind the top
//! bar's menu button as the drawer at every width, or draws no rail, no drawer and no menu button
//! at any width, for a frame with no places to go, such as an editor's.

use crate::cells::{Width, XL_COLS, by_density, page_inset};
use crate::keys::{Key, KeyPress, Pointer, PointerKind};
use crate::look::Look;
use crate::rail::Rail;
use crate::status_line::{NoteTone, StatusLine};
use crate::text;
use crate::top_bar::{TopBar, TopBarFocus};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Clear, Widget};

/// How the shell draws the rail (`railMode`), whatever the app holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailMode {
    /// The rail as the app holds it: in the frame from md, the drawer below it.
    #[default]
    App,
    /// Narrowed to its icons, as a work page with panes of its own asks; its mark widens it for
    /// the reader until the mode changes.
    Collapsed,
    /// Not in the frame: the top bar's menu button opens it as the drawer at every width.
    Hidden,
    /// No rail, no drawer and no menu button at any width, for a frame with no places to go.
    None,
}

/// Where the frame's parts go in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellLayout {
    /// The rail in the frame; `None` below md, where it is a drawer.
    pub rail: Option<Rect>,
    pub top: Rect,
    pub content: Rect,
    /// The status line's rows under the content; none tall, at the window's bottom edge, in a
    /// frame with no foot ([`ShellLayout::without_foot`]).
    pub foot: Rect,
    pub width: Width,
}

impl ShellLayout {
    /// The frame in `window`, the rail `rail_width` columns wide where it stands in the frame.
    pub fn new(look: &Look, window: Rect, rail_width: u16) -> ShellLayout {
        let width = Width::of(window);
        let rail_w = if width == Width::Narrow {
            0
        } else {
            rail_width.min(window.width / 2)
        };
        let main = Rect {
            x: window.x + rail_w,
            width: window.width - rail_w,
            ..window
        };
        let top_h = TopBar::height(look).min(main.height);
        let foot_h = StatusLine::height(look).min(main.height.saturating_sub(top_h));
        ShellLayout {
            rail: (rail_w > 0).then_some(Rect {
                width: rail_w,
                ..window
            }),
            top: Rect { height: top_h, ..main },
            content: Rect {
                y: main.y + top_h,
                height: main.height - top_h - foot_h,
                ..main
            },
            foot: Rect {
                y: main.bottom() - foot_h,
                height: foot_h,
                ..main
            },
            width,
        }
    }

    /// The frame with no foot: the foot's rows given to the content, which reaches the window's
    /// bottom edge, and the foot none tall there.
    pub fn without_foot(mut self) -> ShellLayout {
        self.content.height += self.foot.height;
        self.foot = Rect {
            y: self.foot.bottom(),
            height: 0,
            ..self.foot
        };
        self
    }

    /// The top bar grown by `rows` (its middle's row below md), the content shrunk by them.
    pub fn top_grown(mut self, rows: u16) -> ShellLayout {
        let rows = rows.min(self.content.height);
        self.top.height += rows;
        self.content.y += rows;
        self.content.height -= rows;
        self
    }

    /// The drawer below md: from the window's start, the rail's expanded width, at most the
    /// window less four columns.
    pub fn drawer(window: Rect, rail_width: u16) -> Rect {
        Rect {
            width: rail_width.min(window.width.saturating_sub(4)),
            ..window
        }
    }

    /// The page in the content: the page inset across, a blank row on top at regular.
    pub fn page(&self, look: &Look) -> Rect {
        let inset = page_inset(look, self.content);
        let top = by_density(look, 1, 0);
        Rect {
            x: self.content.x + inset,
            y: self.content.y + top,
            width: self.content.width.saturating_sub(2 * inset),
            height: self.content.height.saturating_sub(top),
        }
    }
}

/// The frame an app lives in: the rail, the top bar and, where the app reports live state, the
/// status line, laid out by [`ShellLayout`], with the rail collapsing and, below md, opening as a drawer. Build it each frame
/// and draw it with its [`ShellState`]; it gives back the page's rectangle.
#[derive(Debug, Clone)]
pub struct Shell<'a> {
    look: &'a Look,
    rail: Rail<'a>,
    top: TopBar<'a>,
    foot: Option<StatusLine<'a>>,
    banner: Option<crate::banner::Banner<'a>>,
    panel: Option<u16>,
    panel_head: Option<crate::side_panel::SidePanel<'a>>,
    panel_toggle: bool,
    panel_strip: bool,
    words: ShellWords,
    tip: Option<crate::button::Tip>,
    page_needs: Option<u16>,
    flush: bool,
    rail_mode: RailMode,
}

/// The words the frame says, with the spec's English defaults, each under its message id
/// (patterns/shell `messages`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellWords {
    /// `shell.menu`: the top bar's menu button below md.
    pub menu: String,
    /// `shell.close`: what closes the drawer.
    pub close: String,
    /// `shell.showPanel` and `shell.hidePanel`: the panel toggle's name while the panel is closed,
    /// and while it is open.
    pub show_panel: String,
    pub hide_panel: String,
    /// `shell.panelTabs`: the panel's strip of tabs at the foot.
    pub panel_tabs: String,
    /// `shell.openPalette`, `shell.openShortcuts`.
    pub open_palette: String,
    pub open_shortcuts: String,
}

impl Default for ShellWords {
    fn default() -> Self {
        ShellWords {
            menu: "Open the navigation".into(),
            close: "Close the navigation".into(),
            show_panel: "Show the panel".into(),
            hide_panel: "Hide the panel".into(),
            panel_tabs: "Panel".into(),
            open_palette: "Open the command palette".into(),
            open_shortcuts: "Show the keyboard shortcuts".into(),
        }
    }
}

impl ShellWords {
    /// A word by its message id (`shell.showPanel`).
    pub fn by_id(&self, id: &str) -> Option<&str> {
        Some(match id {
            "shell.menu" => &self.menu,
            "shell.close" => &self.close,
            "shell.showPanel" => &self.show_panel,
            "shell.hidePanel" => &self.hide_panel,
            "shell.panelTabs" => &self.panel_tabs,
            "shell.openPalette" => &self.open_palette,
            "shell.openShortcuts" => &self.open_shortcuts,
            _ => return None,
        })
    }
}

/// What lives between frames: the rail collapsed or not, the drawer open or not, and where the
/// last frame put what a press can hit.
#[derive(Debug, Clone, Default)]
pub struct ShellState {
    pub collapsed: bool,
    /// Full screen (a kiosk, a wall display): no rail and no top bar, the page filling the window
    /// over the status line.
    pub kiosk: bool,
    /// Below md: the rail open over the page.
    pub drawer: bool,
    /// The top bar's search: what it holds, and whether it is being typed in (`/` or a press).
    pub query: String,
    pub searching: bool,
    /// Keyboard focus on the frame's controls, as the runtime's focus says: the ring is drawn on
    /// them.
    pub rail_focus: Option<(usize, usize)>,
    /// Keyboard focus on a rail parent's fold button and on an entry's more button, by group and
    /// place, as the runtime's focus says; the entry whose menu is open.
    pub rail_fold_focus: Option<(usize, usize)>,
    pub rail_more_focus: Option<(usize, usize)>,
    pub rail_menu: Option<(usize, usize)>,
    /// Where the pointer last moved, for the rail's rows under it.
    rail_hover: Option<Position>,
    rail_folds: Vec<((usize, usize), Rect)>,
    rail_more: Vec<((usize, usize), Rect)>,
    pub top_focus: TopBarFocus,
    /// What the status line says in place of the app's note (a sequence waiting for its second
    /// key).
    pub note: Option<String>,
    /// The expanded rail's width in columns as its edge left it; `None` for its own.
    pub rail_size: Option<u16>,
    /// Keyboard focus on the rail's edge, as the runtime's focus says: its line shows.
    pub edge_focus: bool,
    /// The edge being dragged, and hovered.
    dragging: bool,
    edge_hover: bool,
    rail_own: u16,
    /// The rail collapsed this frame to give the page room, and whether the reader then kept it
    /// open (pressed expand on it).
    gave_way: bool,
    pub kept_open: bool,
    edge: Option<Rect>,
    cursor: Option<Position>,
    window: Rect,
    /// The rail is the drawer this frame: below md, or at every width with railMode hidden.
    narrow: bool,
    entries: Vec<((usize, usize), Rect)>,
    collapse: Option<Rect>,
    menu: Option<Rect>,
    search: Option<Rect>,
    palette: Option<Rect>,
    account: Option<Rect>,
    home: Option<Rect>,
    /// Keyboard focus on the link home and on the account, as the runtime's focus says: in a
    /// strip the status line says their names.
    pub home_focus: bool,
    pub account_focus: bool,
    /// Keyboard focus on one of the rail's foot items, by its place, as the runtime's focus says.
    pub foot_focus: Option<usize>,
    foot_items: Vec<(usize, Rect)>,
    /// What the last move said (a rail entry moved a place), in the status line until the next
    /// key.
    pub said: Option<String>,
    drawer_at: Option<Rect>,
    panel: Option<Rect>,
    banner: Option<Rect>,
    /// Keyboard focus on the rail's back row, as the runtime's focus says.
    pub rail_back_focus: bool,
    rail_back: Option<Rect>,
    rail_body: Option<Rect>,
    /// The side panel's width in columns as its edge left it; `None` for the app's.
    pub panel_size: Option<u16>,
    /// Keyboard focus on the side panel's edge, and on one of its tabs, as the runtime's focus
    /// says: their rings show.
    pub panel_edge_focus: bool,
    pub panel_tab_focus: Option<usize>,
    panel_dragging: bool,
    panel_hover: bool,
    panel_own: u16,
    panel_sheet: bool,
    panel_frame: Option<Rect>,
    panel_edge: Option<Rect>,
    panel_tabs: Vec<(usize, Rect)>,
    /// The panel head's add and more buttons as drawn (`onAdd`, `menu`).
    panel_add: Option<Rect>,
    panel_more: Option<Rect>,
    /// Keyboard focus on the head's add or more button, as the runtime's focus says: its ring
    /// shows.
    pub panel_button_focus: Option<crate::side_panel::SidePanelHit>,
    /// The piece of the panel's head under the pointer: a tab, add or more.
    panel_hit_hover: Option<crate::side_panel::SidePanelHit>,
    /// Keyboard focus on the panel toggle, as the runtime's focus says: its ring shows.
    pub panel_toggle_focus: bool,
    panel_toggle: Option<Rect>,
    panel_toggle_hover: bool,
    panel_open: bool,
    /// From lg up to xl the open panel's column narrows the rail to its icons this frame
    /// (patterns/shell `anatomy.panel`), and the reader widened it again (pressed expand on it):
    /// kept until the narrowing ends.
    narrowed: bool,
    pub widened: bool,
    rail_collapsed: bool,
    /// The panel's strip at the window's foot below md, its tabs as drawn, and keyboard focus on
    /// one of them, as the runtime's focus says: its ring shows.
    strip: Option<Rect>,
    strip_tabs: Vec<(usize, Rect)>,
    pub strip_focus: Option<usize>,
    strip_hover: Option<usize>,
    /// In a frame with no foot, what the status line would say and where it is said
    /// ([`Shell::render_tip`]).
    say: Option<(Rect, Say)>,
}

/// What the status line says in place of the app's note: the runtime's note, or a tip.
#[derive(Debug, Clone)]
enum Say {
    Note(String),
    Tip(crate::button::Tip),
}

/// What a key or a press did to the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    /// Not the frame's: the page's to answer.
    Ignored,
    /// The frame changed (collapsed, expanded, the drawer opened or closed).
    Changed,
    /// A rail entry was pressed, by (group, entry): the app goes there.
    Entry(usize, usize),
    /// The top bar's search took focus, or its query changed: the app reads
    /// [`ShellState::query`].
    Search,
    /// Enter in the top bar's search: it ends, and the app answers the query (opens its first
    /// result, say); focus goes on to the page.
    Submit,
    /// Down in the top bar's search: it ends, and focus goes on to the page's first stop.
    ToPage,
    /// The top bar's command palette button was pressed.
    Palette,
    /// The panel toggle was pressed: the app shows its side panel, or hides it while it shows.
    PanelToggle,
    /// The account control in the rail's foot cell was pressed: open the account menu over
    /// [`ShellState::account`].
    Account,
    /// One of the rail's other foot items was pressed, by its place.
    FootItem(usize),
    /// The link home (the rail's `markHref`) was pressed: the app goes to
    /// [`Rail::home_route`].
    Home,
}

impl<'a> Shell<'a> {
    /// The frame with its rail, its top bar and its foot: a [`StatusLine`], or `None` for a frame
    /// with no foot (an app with no live state to report, parts/status-line's When to use).
    pub fn new(look: &'a Look, rail: Rail<'a>, top: TopBar<'a>, foot: impl Into<Option<StatusLine<'a>>>) -> Shell<'a> {
        Shell {
            look,
            rail,
            top,
            foot: foot.into(),
            banner: None,
            panel: None,
            panel_head: None,
            panel_toggle: false,
            panel_strip: false,
            words: ShellWords::default(),
            tip: None,
            page_needs: None,
            flush: false,
            rail_mode: RailMode::App,
        }
    }

    /// How the rail is drawn (`railMode`), whatever the app holds: narrowed to its icons, hidden
    /// behind the menu button as the drawer at every width, or not at all.
    pub fn rail_mode(mut self, mode: RailMode) -> Self {
        self.rail_mode = mode;
        self
    }

    /// A banner in the shell's slot, between the top bar and the page, not scrolling: a state that
    /// holds (the server not answering). It takes no row while there is none.
    pub fn banner(mut self, banner: Option<crate::banner::Banner<'a>>) -> Self {
        self.banner = banner;
        self
    }

    /// A side panel at the content's end, `width` columns wide (at most half the content), on the
    /// `sidebar` ground behind an edge in `sidebar-border`; below md it covers the page. Its room
    /// is [`ShellState::panel_area`], for the app to draw in.
    /// The columns the page needs (a table's stack width, say): the rail gives way to it,
    /// narrowing toward minSize and then collapsing to its icons, unless the reader dragged its
    /// edge or kept it open.
    pub fn page_needs(mut self, cols: Option<u16>) -> Self {
        self.page_needs = cols;
        self
    }

    /// The page takes the content to its edges, without the page's inset and blank top row: a
    /// frame with padding of its own, such as a [`crate::Kiosk`].
    pub fn page_flush(mut self, on: bool) -> Self {
        self.flush = on;
        self
    }

    pub fn panel(mut self, width: Option<u16>) -> Self {
        self.panel = width;
        self
    }

    /// The side panel's head: its tabs, or its title with one tab. The panel's room
    /// ([`ShellState::panel_area`]) is then under the head's rule.
    pub fn panel_head(mut self, head: Option<crate::side_panel::SidePanel<'a>>) -> Self {
        self.panel_head = head;
        self
    }

    /// The panel toggle (patterns/shell `panelToggle`): the app has a side panel the reader shows
    /// and hides. It stands in the window's top-right corner, a column from its end, on the top
    /// bar's row: over the bar's end while the panel is closed ([`Shell::panel`] None) or a sheet,
    /// in the panel head's corner while it is an open column. A press gives
    /// [`ShellEvent::PanelToggle`]; its name ([`ShellWords`]) is said in the status line while it
    /// has focus.
    pub fn panel_toggle(mut self, on: bool) -> Self {
        self.panel_toggle = on;
        self
    }

    /// The panel's strip (patterns/shell `panelStrip`): below md the side panel's tabs
    /// ([`Shell::panel_head`]) stand in a strip at the window's foot, under the status line, in
    /// place of the toggle; the panel ([`Shell::panel`]) is then a sheet rising from the strip,
    /// across the window from under the top bar, and the strip stays in reach under it. A press
    /// on a tab ([`ShellState::strip_hit`]) raises the sheet on that tab, the open tab lowers it.
    pub fn panel_strip(mut self, on: bool) -> Self {
        self.panel_strip = on;
        self
    }

    pub fn words(mut self, words: ShellWords) -> Self {
        self.words = words;
        self
    }

    /// What the page's focused control would say in a tooltip (principle 23), said in the status
    /// line while no control of the frame's has its own to say: in the foot, or with no foot over
    /// the content's foot rows ([`Shell::render_tip`]).
    pub fn tip(mut self, tip: Option<crate::button::Tip>) -> Self {
        self.tip = tip;
        self
    }

    /// Draw the frame in `window` and give back the page, where the app draws.
    pub fn render(&self, window: Rect, buf: &mut Buffer, state: &mut ShellState) -> Rect {
        let look = self.look;
        buf.set_style(
            window,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        // Below md with panelStrip the panel's tabs take the window's foot rows, under the frame.
        let strip_tabs = self.panel_head.as_ref().map(|h| h.tabs().to_vec()).unwrap_or_default();
        let stripping =
            self.panel_strip && !state.kiosk && Width::of(window) == Width::Narrow && !strip_tabs.is_empty();
        let strip_h = if stripping {
            crate::side_panel::PanelStrip::height(&strip_tabs).min(window.height / 2)
        } else {
            0
        };
        state.strip = (strip_h > 0).then(|| Rect {
            y: window.bottom() - strip_h,
            height: strip_h,
            ..window
        });
        let window = Rect {
            height: window.height - strip_h,
            ..window
        };
        let mut rail = self
            .rail
            .clone()
            .collapsed(state.collapsed, true)
            .focused(state.rail_focus)
            .fold_focused(state.rail_fold_focus)
            .more_focused(state.rail_more_focus)
            .menu_open(state.rail_menu)
            .hover(state.rail_hover)
            .foot_focused(state.foot_focus)
            .size(state.rail_size.or(self.rail.size))
            .edge(state.dragging || state.edge_hover || state.edge_focus)
            .back_focused(state.rail_back_focus);
        // From lg up to xl, the panel open as a column narrows the rail to its icons, so the page
        // between them keeps its room, whatever the app holds; the reader's expand widens it until
        // the narrowing ends (sokkel-ui's `railMode` collapsed, asked by the shell).
        // railMode collapsed narrows it the same way, at every width it stands in the frame.
        let narrowed = !state.kiosk
            && (self.rail_mode == RailMode::Collapsed
                || self.panel.is_some() && Width::of(window) == Width::Wide && window.width < XL_COLS);
        if narrowed != state.narrowed {
            state.narrowed = narrowed;
            state.widened = false;
        }
        if narrowed {
            rail = rail.collapsed(!state.widened, true);
        }
        // railMode hidden and none keep the rail out of the frame; hidden opens it as the drawer.
        let framed = matches!(self.rail_mode, RailMode::App | RailMode::Collapsed);
        // The rail gives way to a page that needs more room: narrower, down to minSize, then
        // collapsed to its icons. A width the reader dragged, or a rail they kept open, wins.
        state.gave_way = false;
        if let Some(need) = self.page_needs
            && framed
            && !state.kiosk
            && !rail.is_collapsed()
            && !state.kept_open
            && state.rail_size.is_none()
            && Width::of(window) != Width::Narrow
        {
            let page_w = |rail_w: u16| ShellLayout::new(look, window, rail_w).page(look).width;
            if page_w(rail.width()) < need {
                let (min, _, _) = Rail::sizes();
                let fits = (min..rail.width()).rev().find(|&w| page_w(w) >= need);
                rail = match fits {
                    Some(w) => rail.size(Some(w)),
                    None => {
                        state.gave_way = true;
                        rail.collapsed(true, true)
                    }
                };
            }
        }
        let shell = if state.kiosk {
            let foot_h = if self.foot.is_some() {
                StatusLine::height(look).min(window.height)
            } else {
                0
            };
            ShellLayout {
                rail: None,
                top: Rect { height: 0, ..window },
                content: Rect {
                    height: window.height - foot_h,
                    ..window
                },
                foot: Rect {
                    y: window.bottom() - foot_h,
                    height: foot_h,
                    ..window
                },
                width: Width::of(window),
            }
        } else {
            // A top bar with a middle below md takes a second row for it.
            let l = ShellLayout::new(look, window, if framed { rail.width() } else { 0 });
            let more = self
                .top
                .clone()
                .window(l.width)
                .rows()
                .saturating_sub(TopBar::height(look));
            let l = if self.foot.is_some() { l } else { l.without_foot() };
            l.top_grown(more)
        };
        state.window = window;
        // Where the rail is the drawer: below md, or at every width with railMode hidden; never
        // with none.
        state.narrow = match self.rail_mode {
            RailMode::None => false,
            RailMode::Hidden => true,
            _ => shell.width == Width::Narrow,
        };
        state.rail_collapsed = shell.rail.is_some() && rail.is_collapsed();
        // The edge: the rail's last column, resizing it while it is expanded beside the content.
        state.edge = shell
            .rail
            .filter(|_| !rail.is_collapsed() && shell.width != Width::Narrow)
            .map(|r| Rect::new(r.right() - 1, r.y, 1, r.height));
        // The rail's own width (fitted, or the app's), which Enter on the edge puts back.
        state.rail_own = self.rail.clone().collapsed(false, false).size(self.rail.size).width();
        if !state.narrow {
            state.drawer = false;
        }
        state.entries.clear();
        state.rail_folds.clear();
        state.rail_more.clear();
        state.collapse = None;
        state.account = None;
        state.foot_items.clear();
        state.home = None;
        state.drawer_at = None;
        state.rail_back = None;
        state.rail_body = None;
        if let Some(r) = shell.rail {
            (&rail).render(r, buf);
            let l = rail.layout(r, 0);
            state.entries = l.entries;
            state.rail_folds = l.folds;
            state.rail_more = l.more;
            state.collapse = l.collapse;
            state.account = l.account;
            state.foot_items = l.foot_items;
            state.home = l.home;
            state.rail_back = l.back;
            state.rail_body = l.body;
        }
        // The side panel as a column from lg: at the window's end beside the content, level with
        // the top bar, the bar and the content narrowed by it (patterns/shell, desktop). Below lg
        // it is a sheet over the page, placed after the banner.
        let mut shell = shell;
        state.panel = None;
        state.panel_edge = None;
        state.panel_frame = None;
        state.panel_tabs.clear();
        state.panel_add = None;
        state.panel_more = None;
        state.panel_sheet = false;
        let panel = self.panel.filter(|_| !state.kiosk && shell.content.width > 8);
        let sheet = shell.width != Width::Wide;
        if let Some(w) = panel {
            state.panel_own = w;
        }
        if let Some(w) = panel.filter(|_| !sheet) {
            let (min, _, max) = crate::side_panel::SidePanel::sizes();
            let w = state
                .panel_size
                .unwrap_or(w)
                .clamp(min, max)
                .min(shell.content.width / 2);
            shell.top.width -= w;
            shell.content.width -= w;
            state.panel_frame = Some(Rect {
                x: shell.content.right(),
                y: shell.top.y,
                width: w,
                height: shell.top.height + shell.content.height,
            });
        }
        // The panel toggle in the window's top-right corner, a column from its end, on the top
        // bar's row: over the bar's end while the panel is closed or a sheet (the bar keeps its
        // room), in the panel head's corner while the panel is an open column.
        // With the panel's strip the tabs stand in its place.
        state.panel_toggle = (self.panel_toggle && !stripping && shell.top.height > 0 && window.width >= 16)
            .then(|| Rect::new(window.right() - 4, window.y, 3, 1));
        state.panel_open = panel.is_some();
        let mut top = self
            .top
            .clone()
            .window(shell.width)
            .panel_toggle(state.panel_toggle.is_some() && state.panel_frame.is_none());
        if self.rail_mode != RailMode::App && self.rail_mode != RailMode::Collapsed {
            top = top.menu_button(self.rail_mode == RailMode::Hidden);
        }
        if top.has_search() {
            top = top.search(state.query.clone());
        }
        top = top.focus(if state.searching {
            TopBarFocus::Search
        } else {
            state.top_focus
        });
        let l = if shell.top.height > 0 {
            top.layout(shell.top)
        } else {
            crate::top_bar::TopBarLayout::default()
        };
        (state.menu, state.search, state.palette) = (l.menu, l.search, l.palette);
        if l.search.is_none() {
            state.searching = false;
        }
        state.cursor = l.search.filter(|_| state.searching).map(|r| {
            let room = r.width.saturating_sub(4) as usize;
            Position::new(r.x + 3 + text::width(&state.query).min(room) as u16, r.y)
        });
        if shell.top.height > 0 {
            (&top).render(shell.top, buf);
        }
        // The banner's row, and the whole of its words in the status line when they are cut short.
        // The panel toggle's name while it has focus.
        let mut tip = state
            .panel_toggle
            .filter(|_| state.panel_toggle_focus)
            .map(|_| crate::button::Tip {
                words: if state.panel_open {
                    self.words.hide_panel.clone()
                } else {
                    self.words.show_panel.clone()
                },
                shortcut: None,
            });
        // The panel head's add or more button's name while it has focus.
        if tip.is_none()
            && let (Some(hit), Some(h)) = (state.panel_button_focus, &self.panel_head)
        {
            tip = h
                .button_tip(hit)
                .map(|words| crate::button::Tip { words, shortcut: None });
        }
        state.banner = None;
        if let Some(b) = &self.banner
            && shell.content.height > 1
        {
            let row = Rect {
                height: 1,
                ..shell.content
            };
            b.render(row, buf);
            state.banner = Some(row);
            if let Some(words) = b.focus_tip() {
                tip = tip.or(Some(crate::button::Tip { words, shortcut: None }));
            } else if b.cut(shell.content.width) {
                tip = tip.or(Some(crate::button::Tip {
                    words: b.words().to_string(),
                    shortcut: None,
                }));
            }
            shell.content.y += 1;
            shell.content.height -= 1;
        }
        // Below lg the side panel is a sheet over the page under the top bar and the banner, drawn
        // after the page (`render_panel`): the window's width less 6 columns (48 px), from its
        // end, over the rail too.
        // With the panel's strip, the sheet rises from the strip across the window, from under the
        // top bar and the banner, over the status line.
        if panel.is_some() && sheet {
            let w = window.width.saturating_sub(6).max(8);
            state.panel_frame = Some(if stripping {
                Rect {
                    x: window.x,
                    width: window.width,
                    height: window.bottom() - shell.content.y,
                    ..shell.content
                }
            } else {
                Rect {
                    x: shell.content.right().saturating_sub(w),
                    width: w,
                    ..shell.content
                }
            });
            state.panel_sheet = true;
        }
        if let Some(r) = state.panel_frame {
            let inner = state.panel_inner(r);
            let head = self
                .panel_head
                .as_ref()
                .map(|h| h.clone().sheet(sheet).strip_sheet(state.rising()));
            let room = match &head {
                Some(h) => {
                    let l = h.layout(inner);
                    state.panel_tabs = l.tabs;
                    (state.panel_add, state.panel_more) = (l.add, l.more);
                    l.content
                }
                None => inner,
            };
            state.panel = Some(room);
            if !sheet {
                state.panel_edge = Some(Rect { width: 1, ..r });
                self.draw_panel(buf, state);
            }
        }
        self.draw_toggle(buf, state);
        // Else a focused rail entry's words: a collapsed one's label, a cut one's whole.
        // In a strip, the tile's and the account's names while they have focus (their tooltips),
        // and a foot item's label. What the last move said comes first.
        let said = state
            .said
            .clone()
            .map(|words| crate::button::Tip { words, shortcut: None });
        let tip = said
            .or(tip)
            .or_else(|| {
                rail.tip()
                    .or_else(|| rail.compact_tip(state.home_focus, state.account_focus))
                    .or_else(|| state.foot_focus.and_then(|k| rail.foot_tip(k)))
                    .map(|words| crate::button::Tip { words, shortcut: None })
            })
            .or_else(|| self.tip.clone());
        let say = match (&state.note, tip) {
            (Some(note), _) => Some(Say::Note(note.clone())),
            (None, Some(tip)) => Some(Say::Tip(tip)),
            (None, None) => None,
        };
        state.say = None;
        match &self.foot {
            Some(foot) => match say {
                Some(Say::Note(note)) => (&foot.clone().note(note, NoteTone::Plain)).render(shell.foot, buf),
                Some(Say::Tip(tip)) => (&foot.clone().tip(Some(tip))).render(shell.foot, buf),
                None => foot.render(shell.foot, buf),
            },
            // No foot: what the status line would say is drawn over the content's foot rows
            // after the page (`render_tip`), the page where it was.
            None => {
                let h = StatusLine::height(look).min(shell.content.height);
                state.say = say.filter(|_| h > 0).map(|say| {
                    let at = Rect {
                        y: shell.content.bottom() - h,
                        height: h,
                        ..shell.foot
                    };
                    (at, say)
                });
            }
        }
        self.draw_strip(buf, state);
        if self.flush { shell.content } else { shell.page(look) }
    }

    /// The panel's strip at the window's foot, with its tabs, while it shows.
    fn draw_strip(&self, buf: &mut Buffer, state: &mut ShellState) {
        state.strip_tabs.clear();
        let (Some(r), Some(head)) = (state.strip, &self.panel_head) else {
            return;
        };
        let strip = crate::side_panel::PanelStrip::new(self.look, head.tabs().to_vec())
            .active(head.active_tab())
            .open(state.panel_open)
            .focused(state.strip_focus)
            .hovered(state.strip_hover);
        strip.render(r, buf);
        state.strip_tabs = strip.layout(r);
    }

    /// In a frame with no foot, what the status line would say (the runtime's note, a focused
    /// control's tip, what the last move said), drawn as a status line over the content's foot
    /// rows while there is something to say: call it after the page, before the panel's sheet and
    /// the drawer. The page keeps its room; with a foot, or nothing to say, it draws nothing.
    pub fn render_tip(&self, buf: &mut Buffer, state: &ShellState) {
        if self.foot.is_some() {
            return;
        }
        let Some((at, say)) = &state.say else { return };
        let at = at.intersection(buf.area);
        Clear.render(at, buf);
        let line = StatusLine::new(self.look);
        match say {
            Say::Note(note) => (&line.note(note.clone(), NoteTone::Plain)).render(at, buf),
            Say::Tip(tip) => (&line.tip(Some(tip.clone()))).render(at, buf),
        }
    }

    /// The side panel's ground, start edge and head in [`ShellState`]'s frame for it.
    fn draw_panel(&self, buf: &mut Buffer, state: &ShellState) {
        let Some(r) = state.panel_frame else { return };
        let look = self.look;
        let t = |c| look.terminal(c);
        let key = if state.panel_sheet {
            "side-panel.base.sheet.panel"
        } else {
            "side-panel.base.rest.panel"
        };
        let panel = |f: &str, or: &str| look.paint(key, f).unwrap_or_else(|| look.color(or));
        let ground = panel("ground", "sidebar");
        ratatui::widgets::Clear.render(r, buf);
        buf.set_style(
            r,
            Style::new().bg(t(ground)).fg(t(look
                .paint("side-panel.base.rest.title", "ink")
                .unwrap_or_else(|| look.color("sidebar-foreground")))),
        );
        // The start edge, a column of the box's down: the resize edge in primary while it has
        // focus, is dragged or hovered.
        let lit = !state.panel_sheet && (state.panel_edge_focus || state.panel_dragging || state.panel_hover);
        let edge = if lit {
            look.paint("side-panel.base.focus.edge", "ground")
                .unwrap_or_else(|| look.color("primary"))
        } else {
            panel("edge", "border-strong")
        };
        // A sheet rising from the strip runs across the window: it has no start edge.
        let rising = state.rising();
        if !rising {
            let down = look.box_glyphs("radius-surface").down;
            for y in r.y..r.bottom() {
                buf[(r.x, y)].set_symbol(down).set_fg(t(edge)).set_bg(t(ground));
            }
        }
        if let Some(h) = &self.panel_head {
            h.clone()
                .sheet(state.panel_sheet)
                .strip_sheet(rising)
                .focused(state.panel_tab_focus)
                .focused_button(state.panel_button_focus)
                .hit_hovered(state.panel_hit_hover)
                .render(state.panel_inner(r), buf, !rising);
            if lit {
                // The tee keeps the edge's color while the edge is lit.
                buf[(r.x, r.y + 1)].set_fg(t(edge));
            }
        }
    }

    /// The side panel's sheet below lg, over what the page drew under the scrim: call it after
    /// the page, before the panel's content. A column is drawn with the frame.
    pub fn render_panel(&self, buf: &mut Buffer, state: &mut ShellState) {
        if state.panel_sheet {
            self.draw_panel(buf, state);
            // The toggle stands over the scrim, in reach, as sokkel-ui's over its sheet; so does
            // the panel's strip under a sheet rising from it.
            self.draw_toggle(buf, state);
            self.draw_strip(buf, state);
        }
    }

    /// The panel toggle (patterns/shell `panelToggle`): its glyph a column in from each end, in
    /// `muted-foreground`, `foreground` while the panel is open; hovered on the `hover` ground in
    /// `foreground`; keyboard focus the focus ring's bars in `ring` in the columns beside it. It has
    /// no ground of its own at rest, so it keeps the bar's, the panel head's or the scrim's.
    fn draw_toggle(&self, buf: &mut Buffer, state: &ShellState) {
        let Some(r) = state.panel_toggle.map(|r| r.intersection(buf.area)) else {
            return;
        };
        if r.width < 3 {
            return;
        }
        let look = self.look;
        let t = |c| look.terminal(c);
        let glyphs = look.glyphs();
        let toggle = |state: &str, field: &str| look.paint(&format!("shell.base.{state}.panelToggle"), field);
        let (ink, ground) = if state.panel_toggle_hover {
            (toggle("hover", "ink"), toggle("hover", "ground"))
        } else if state.panel_open {
            (toggle("panelOpen", "ink"), None)
        } else {
            (toggle("rest", "ink"), None)
        };
        let ink = ink.unwrap_or_else(|| look.color("muted-foreground"));
        for x in r.x..r.right() {
            let cell = &mut buf[(x, r.y)];
            cell.set_symbol(" ");
            if let Some(g) = ground {
                cell.set_bg(t(g));
            }
        }
        buf[(r.x + 1, r.y)].set_symbol(glyphs.panel_right).set_fg(t(ink));
        if state.panel_toggle_focus {
            let ring = t(look.color("ring"));
            if r.x > buf.area.x {
                buf[(r.x - 1, r.y)].set_symbol(glyphs.ring_start).set_fg(ring);
            }
            if r.right() < buf.area.right() {
                buf[(r.right(), r.y)].set_symbol(glyphs.ring_end).set_fg(ring);
            }
        }
    }

    /// The drawer, over what the page drew: call it after the page, before the app's layers.
    pub fn render_drawer(&self, buf: &mut Buffer, state: &mut ShellState) {
        if !(state.drawer && state.narrow) {
            return;
        }
        let rail = self
            .rail
            .clone()
            .collapsed(false, false)
            .focused(state.rail_focus)
            .fold_focused(state.rail_fold_focus)
            .more_focused(state.rail_more_focus)
            .menu_open(state.rail_menu)
            .hover(state.rail_hover)
            .foot_focused(state.foot_focus)
            .back_focused(state.rail_back_focus);
        let r = ShellLayout::drawer(state.window, rail.width());
        Clear.render(r, buf);
        (&rail).render(r, buf);
        let l = rail.layout(r, 0);
        state.entries = l.entries;
        state.rail_folds = l.folds;
        state.rail_more = l.more;
        state.account = l.account;
        state.foot_items = l.foot_items;
        state.home = l.home;
        state.rail_back = l.back;
        state.rail_body = l.body;
        state.drawer_at = Some(r);
    }
}

impl ShellState {
    /// Where the terminal's cursor stands while the search is typed in.
    pub fn cursor_position(&self) -> Option<Position> {
        self.cursor
    }

    /// Focus the top bar's search (`/`), where the bar has one.
    pub fn focus_search(&mut self) -> bool {
        self.searching = self.search.is_some();
        self.searching
    }

    /// A key the frame answers: typed into the search while it has focus (Enter submits it, Down
    /// goes on to the page, Escape clears a query and then leaves, Tab leaves), Escape closes the
    /// drawer, and leaves full screen.
    pub fn key(&mut self, key: KeyPress) -> ShellEvent {
        if self.kiosk && key.is(Key::Escape) {
            self.kiosk = false;
            return ShellEvent::Changed;
        }
        if self.searching {
            match key.key {
                Key::Char(c) if !key.ctrl && !key.alt => self.query.push(c),
                Key::Backspace => {
                    self.query.pop();
                }
                Key::Escape if !self.query.is_empty() => self.query.clear(),
                Key::Enter => {
                    self.searching = false;
                    return ShellEvent::Submit;
                }
                Key::Down => {
                    self.searching = false;
                    return ShellEvent::ToPage;
                }
                Key::Escape | Key::Tab | Key::BackTab => {
                    self.searching = false;
                    return ShellEvent::Changed;
                }
                _ => return ShellEvent::Ignored,
            }
            return ShellEvent::Search;
        }
        if self.drawer && key.is(Key::Escape) {
            self.drawer = false;
            return ShellEvent::Changed;
        }
        ShellEvent::Ignored
    }

    /// Open or close the drawer (the menu button's press, or an app's key).
    pub fn toggle_drawer(&mut self) {
        self.drawer = self.narrow && !self.drawer;
    }

    /// A pointer event on the frame: the rail's collapse, the menu button, an entry, the search,
    /// the palette button; with the drawer open, a press outside it closes it.
    pub fn pointer(&mut self, p: Pointer) -> ShellEvent {
        // The side panel's edge: a press takes it, a drag moves it (the panel grows toward the
        // start), a release lets it go.
        let on_toggle = self.panel_toggle.is_some_and(|r| r.contains(p.at)) && self.drawer_at.is_none();
        match p.kind {
            PointerKind::Press if on_toggle => return ShellEvent::PanelToggle,
            PointerKind::Move if on_toggle != self.panel_toggle_hover => {
                self.panel_toggle_hover = on_toggle;
                return ShellEvent::Changed;
            }
            _ => {}
        }
        if p.kind == PointerKind::Move {
            // The rail's rows under the pointer: their hover ground, and their more buttons.
            self.rail_hover = Some(p.at);
            let over = self.strip_hit(p.at).filter(|_| self.drawer_at.is_none());
            if over != self.strip_hover {
                self.strip_hover = over;
                return ShellEvent::Changed;
            }
            let on_head = self.panel_hit(p.at).filter(|_| self.drawer_at.is_none());
            if on_head != self.panel_hit_hover {
                self.panel_hit_hover = on_head;
                return ShellEvent::Changed;
            }
        }
        let on_panel_edge = self.panel_edge.is_some_and(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Press if on_panel_edge => {
                self.panel_dragging = true;
                return ShellEvent::Changed;
            }
            PointerKind::Drag if self.panel_dragging => {
                if let Some(frame) = self.panel_frame {
                    let (min, _, max) = crate::side_panel::SidePanel::sizes();
                    let size = frame.right().saturating_sub(p.at.x).clamp(min, max);
                    self.panel_size = Some(size);
                }
                return ShellEvent::Changed;
            }
            PointerKind::Release if self.panel_dragging => {
                self.panel_dragging = false;
                return ShellEvent::Changed;
            }
            PointerKind::Move if on_panel_edge != self.panel_hover => {
                self.panel_hover = on_panel_edge;
            }
            _ => {}
        }
        // The edge: a press takes it, a drag moves it, a release lets it go.
        let on_edge = self.edge.is_some_and(|r| r.contains(p.at));
        match p.kind {
            PointerKind::Press if on_edge && self.drawer_at.is_none() => {
                self.dragging = true;
                return ShellEvent::Changed;
            }
            PointerKind::Drag if self.dragging => {
                if let Some(edge) = self.edge {
                    let (min, _, max) = Rail::sizes();
                    let x0 = edge
                        .right()
                        .saturating_sub(self.rail_size.unwrap_or(self.rail_own).clamp(min, max));
                    let size = (p.at.x + 1).saturating_sub(x0).clamp(min, max);
                    self.rail_size = Some(size);
                }
                return ShellEvent::Changed;
            }
            PointerKind::Release if self.dragging => {
                self.dragging = false;
                return ShellEvent::Changed;
            }
            PointerKind::Move => {
                let was = self.edge_hover;
                self.edge_hover = on_edge;
                return if was != on_edge {
                    ShellEvent::Changed
                } else {
                    ShellEvent::Ignored
                };
            }
            _ => {}
        }
        if p.kind != PointerKind::Press {
            return ShellEvent::Ignored;
        }
        let at = p.at;
        let hit = |r: Option<Rect>| r.is_some_and(|r| r.contains(at));
        let entry = self.entries.iter().find(|(_, r)| r.contains(at)).map(|(e, _)| *e);
        let foot_item = self.foot_items.iter().find(|(_, r)| r.contains(at)).map(|(k, _)| *k);
        if let Some(drawer) = self.drawer_at {
            if hit(self.account) {
                return ShellEvent::Account;
            }
            self.drawer = false;
            if let Some(k) = foot_item {
                return ShellEvent::FootItem(k);
            }
            if hit(self.home) {
                return ShellEvent::Home;
            }
            return match entry {
                Some((g, e)) => ShellEvent::Entry(g, e),
                None if drawer.contains(at) => {
                    self.drawer = true;
                    ShellEvent::Ignored
                }
                None => ShellEvent::Changed,
            };
        }
        if hit(self.home) {
            return ShellEvent::Home;
        }
        if hit(self.collapse) {
            self.toggle_rail();
            return ShellEvent::Changed;
        }
        if hit(self.menu) {
            self.toggle_drawer();
            return ShellEvent::Changed;
        }
        if let Some((g, e)) = entry {
            return ShellEvent::Entry(g, e);
        }
        if hit(self.account) {
            return ShellEvent::Account;
        }
        if let Some(k) = foot_item {
            return ShellEvent::FootItem(k);
        }
        if hit(self.search) {
            self.searching = true;
            return ShellEvent::Search;
        }
        if self.searching {
            self.searching = false;
        }
        if hit(self.palette) {
            return ShellEvent::Palette;
        }
        ShellEvent::Ignored
    }

    /// The rail's entries as drawn, by (group, entry), in the frame or in the open drawer.
    pub fn entries(&self) -> &[((usize, usize), Rect)] {
        &self.entries
    }

    /// The rail's fold buttons as drawn, by their parent's (group, entry): each a stop after it.
    pub fn rail_folds(&self) -> &[((usize, usize), Rect)] {
        &self.rail_folds
    }

    /// The rail's more buttons as drawn, by their entry's (group, entry): each a stop after it
    /// (and its fold button), opening its menu.
    pub fn rail_more(&self) -> &[((usize, usize), Rect)] {
        &self.rail_more
    }

    /// The top bar's menu button as drawn: below md, it opens the rail as the drawer.
    pub fn menu_area(&self) -> Option<Rect> {
        self.menu
    }

    /// Whether the drawer is drawn this frame: open, and the window below md.
    pub fn drawer_shown(&self) -> bool {
        self.drawer && self.narrow
    }

    /// The top bar's search field and palette button as drawn.
    pub fn search_area(&self) -> Option<Rect> {
        self.search
    }

    pub fn palette_area(&self) -> Option<Rect> {
        self.palette
    }

    /// Where the account control was drawn: the account menu opens over it.
    pub fn account(&self) -> Option<Rect> {
        self.account
    }

    /// Where the rail's other foot items were drawn, by their place.
    pub fn foot_items(&self) -> &[(usize, Rect)] {
        &self.foot_items
    }

    /// Where the link home was drawn (the expanded head's mark and name, a strip's tile).
    pub fn home_area(&self) -> Option<Rect> {
        self.home
    }

    /// The banner's row, while one shows: its actions and its dismiss are pressed there
    /// ([`crate::Banner::hit`]).
    pub fn banner_area(&self) -> Option<Rect> {
        self.banner
    }

    /// The side panel's room, while one shows: the app draws its content there.
    pub fn panel_area(&self) -> Option<Rect> {
        self.panel
    }

    /// Whether the rail collapsed to its icons this frame to give the page room.
    pub fn gave_way(&self) -> bool {
        self.gave_way
    }

    /// Whether the open panel's column narrowed the rail this frame (from lg up to xl), whether
    /// or not the reader widened it again.
    pub fn narrowed(&self) -> bool {
        self.narrowed
    }

    /// Whether the rail in the frame is drawn as its icons this frame: collapsed, given way,
    /// narrowed by the panel, or a strip.
    pub fn rail_collapsed(&self) -> bool {
        self.rail_collapsed
    }

    /// Whether the rail is folded to its icons as the collapse control turns it: narrowed by the
    /// panel and not widened, given way, or collapsed as the app holds it. What the palette's
    /// command offers (Expand or Collapse) follows it.
    pub fn rail_folded(&self) -> bool {
        if self.narrowed {
            !self.widened
        } else {
            self.collapsed || self.gave_way
        }
    }

    /// The rail's collapse control, pressed or asked for: expand on a rail that gave way keeps it
    /// open, on a rail the panel narrowed widens it (and collapse narrows it again); else it
    /// turns the rail as the app holds it.
    pub fn toggle_rail(&mut self) {
        if self.gave_way {
            self.kept_open = true;
        } else if self.narrowed {
            self.widened = !self.widened;
        } else {
            self.collapsed = !self.collapsed;
        }
    }

    /// The panel's strip at the window's foot, while it shows (below md, with panelStrip).
    pub fn strip_area(&self) -> Option<Rect> {
        self.strip
    }

    /// The strip's tabs as drawn, by their place.
    pub fn strip_tabs(&self) -> &[(usize, Rect)] {
        &self.strip_tabs
    }

    /// The strip's tab a press at `at` lands on.
    pub fn strip_hit(&self, at: Position) -> Option<usize> {
        self.strip_tabs.iter().find(|(_, r)| r.contains(at)).map(|(k, _)| *k)
    }

    /// Whether the panel is a sheet rising from the strip.
    fn rising(&self) -> bool {
        self.panel_sheet && self.strip.is_some()
    }

    /// The panel's room inside its frame `r`: behind its start edge, or the whole of a sheet
    /// rising from the strip.
    fn panel_inner(&self, r: Rect) -> Rect {
        if self.rising() {
            r
        } else {
            Rect {
                x: r.x + 1,
                width: r.width.saturating_sub(1),
                ..r
            }
        }
    }

    /// Whether the rail's edge is being dragged.
    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// Where the rail's edge stands, while it resizes the rail.
    pub fn edge_area(&self) -> Option<Rect> {
        self.edge
    }

    /// A key on the focused edge: Left and Right move it two columns (16 px), Home and End go to
    /// the narrowest and the widest, Enter puts back its own width.
    pub fn edge_key(&mut self, key: crate::keys::KeyPress) -> bool {
        use crate::keys::Key;
        let (min, _, max) = Rail::sizes();
        let own = self.rail_own.clamp(min, max);
        let now = self.rail_size.unwrap_or(own).clamp(min, max);
        let to = match key.key {
            Key::Left => now.saturating_sub(2).max(min),
            Key::Right => (now + 2).min(max),
            Key::Home => min,
            Key::End => max,
            Key::Enter => own,
            _ => return false,
        };
        self.rail_size = (to != own).then_some(to);
        true
    }

    /// The rail's back row, over a body with its places behind it.
    pub fn rail_back_area(&self) -> Option<Rect> {
        self.rail_back
    }

    /// The rail body's room, while the expanded rail shows its body: the app draws it there.
    pub fn rail_body_area(&self) -> Option<Rect> {
        self.rail_body
    }

    /// Where the side panel's resize edge stands, while it is a column.
    pub fn panel_edge_area(&self) -> Option<Rect> {
        self.panel_edge
    }

    /// The panel toggle as drawn, while the shell has one.
    pub fn panel_toggle_area(&self) -> Option<Rect> {
        self.panel_toggle
    }

    /// The side panel's tabs as drawn, by their place.
    pub fn panel_tabs(&self) -> &[(usize, Rect)] {
        &self.panel_tabs
    }

    /// The side panel head's add button as drawn (`onAdd`).
    pub fn panel_add_area(&self) -> Option<Rect> {
        self.panel_add
    }

    /// The side panel head's more button as drawn (the panel's `menu`): the app's menu opens
    /// under it.
    pub fn panel_more_area(&self) -> Option<Rect> {
        self.panel_more
    }

    /// The piece of the side panel's head at `at`: a tab, add or more.
    pub fn panel_hit(&self, at: Position) -> Option<crate::side_panel::SidePanelHit> {
        use crate::side_panel::SidePanelHit;
        if self.panel_add.is_some_and(|r| r.contains(at)) {
            return Some(SidePanelHit::Add);
        }
        if self.panel_more.is_some_and(|r| r.contains(at)) {
            return Some(SidePanelHit::More);
        }
        self.panel_tabs
            .iter()
            .find(|(_, r)| r.contains(at))
            .map(|(k, _)| SidePanelHit::Tab(*k))
    }

    /// Whether the side panel is a sheet over the page (below lg), and where it stands.
    pub fn panel_sheet(&self) -> Option<Rect> {
        self.panel_frame.filter(|_| self.panel_sheet)
    }

    /// A key on the side panel's focused edge: Left 2 columns (16 px) wider, Right narrower, Home
    /// and End the narrowest and the widest, Enter back to the app's width.
    pub fn panel_edge_key(&mut self, key: crate::keys::KeyPress) -> bool {
        use crate::keys::Key;
        if key.ctrl || key.alt {
            return false;
        }
        let (min, _, max) = crate::side_panel::SidePanel::sizes();
        let own = self.panel_own.clamp(min, max);
        let now = self.panel_frame.map_or(own, |r| r.width).clamp(min, max);
        let to = match key.key {
            Key::Left => (now + 2).min(max),
            Key::Right => now.saturating_sub(2).max(min),
            Key::Home => min,
            Key::End => max,
            Key::Enter => own,
            _ => return false,
        };
        self.panel_size = (to != own).then_some(to);
        true
    }

    /// Whether a press at `at` lands on the open drawer, which stands over the page.
    pub fn covers(&self, at: Position) -> bool {
        self.drawer_at.is_some_and(|r| r.contains(at))
    }
}
