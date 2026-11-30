//! The shell, from sokkel-design `patterns/shell`: where the frame's parts go.
//!
//! The rail runs the window's full height at its start, its head as tall as the top bar and its
//! foot cell level with the status line, so head and bar, foot cell and status line read as one
//! strip each across the window. Below md (90 columns) the rail is a drawer over the content from
//! the start, drawn expanded. The page sits in the content at the page inset, a blank row on top at
//! regular (the pattern's `cells` note).

use crate::cells::{Width, by_density, page_inset};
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

/// Where the frame's parts go in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellLayout {
    /// The rail in the frame; `None` below md, where it is a drawer.
    pub rail: Option<Rect>,
    pub top: Rect,
    pub content: Rect,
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

/// The frame an app lives in: the rail, the top bar and the status line, laid out by
/// [`ShellLayout`], with the rail collapsing and, below md, opening as a drawer. Build it each frame
/// and draw it with its [`ShellState`]; it gives back the page's rectangle.
#[derive(Debug, Clone)]
pub struct Shell<'a> {
    look: &'a Look,
    rail: Rail<'a>,
    top: TopBar<'a>,
    foot: StatusLine<'a>,
    banner: Option<crate::banner::Banner<'a>>,
    panel: Option<u16>,
    page_needs: Option<u16>,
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
    narrow: bool,
    entries: Vec<((usize, usize), Rect)>,
    collapse: Option<Rect>,
    menu: Option<Rect>,
    search: Option<Rect>,
    palette: Option<Rect>,
    account: Option<Rect>,
    drawer_at: Option<Rect>,
    panel: Option<Rect>,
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
    /// The account control in the rail's foot cell was pressed: open the account menu over
    /// [`ShellState::account`].
    Account,
}

impl<'a> Shell<'a> {
    pub fn new(look: &'a Look, rail: Rail<'a>, top: TopBar<'a>, foot: StatusLine<'a>) -> Shell<'a> {
        Shell {
            look,
            rail,
            top,
            foot,
            banner: None,
            panel: None,
            page_needs: None,
        }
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

    pub fn panel(mut self, width: Option<u16>) -> Self {
        self.panel = width;
        self
    }

    /// Draw the frame in `window` and give back the page, where the app draws.
    pub fn render(&self, window: Rect, buf: &mut Buffer, state: &mut ShellState) -> Rect {
        let look = self.look;
        buf.set_style(
            window,
            Style::new().bg(look.token("background")).fg(look.token("foreground")),
        );
        let mut rail = self
            .rail
            .clone()
            .collapsed(state.collapsed, true)
            .focused(state.rail_focus)
            .size(state.rail_size.or(self.rail.size))
            .edge(state.dragging || state.edge_hover || state.edge_focus);
        // The rail gives way to a page that needs more room: narrower, down to minSize, then
        // collapsed to its icons. A width the reader dragged, or a rail they kept open, wins.
        state.gave_way = false;
        if let Some(need) = self.page_needs
            && !state.kiosk
            && !state.collapsed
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
            let foot_h = StatusLine::height(look).min(window.height);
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
            ShellLayout::new(look, window, rail.width())
        };
        state.window = window;
        state.narrow = shell.width == Width::Narrow;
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
        state.collapse = None;
        state.account = None;
        state.drawer_at = None;
        if let Some(r) = shell.rail {
            (&rail).render(r, buf);
            let l = rail.layout(r, 0);
            state.entries = l.entries;
            state.collapse = l.collapse;
            state.account = l.account;
        }
        let mut top = self.top.clone().window(shell.width);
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
        let mut shell = shell;
        let mut tip = None;
        if let Some(b) = &self.banner
            && shell.content.height > 1
        {
            b.render(
                Rect {
                    height: 1,
                    ..shell.content
                },
                buf,
            );
            if b.cut(shell.content.width) {
                tip = Some(crate::button::Tip {
                    words: b.words().to_string(),
                    shortcut: None,
                });
            }
            shell.content.y += 1;
            shell.content.height -= 1;
        }
        // The side panel at the content's end, or over the page below md.
        state.panel = None;
        if let Some(w) = self.panel.filter(|_| !state.kiosk && shell.content.width > 8) {
            let narrow = shell.width == Width::Narrow;
            let w = if narrow {
                shell.content.width
            } else {
                w.min(shell.content.width / 2)
            };
            let r = Rect {
                x: shell.content.right() - w,
                width: w,
                ..shell.content
            };
            let panel = |f: &str, or: &str| {
                look.paint("side-panel.base.rest.panel", f)
                    .unwrap_or_else(|| look.color(or))
            };
            let ground = panel("ground", "sidebar");
            buf.set_style(r, Style::new().bg(look.terminal(ground)));
            let edge = panel("edge", "sidebar-border");
            let glyphs = look.glyphs();
            if !narrow {
                for y in r.y..r.bottom() {
                    buf[(r.x, y)]
                        .set_symbol(glyphs.scroll_track)
                        .set_fg(look.terminal(edge))
                        .set_bg(look.terminal(ground));
                }
            }
            let inner = if narrow {
                r
            } else {
                Rect {
                    x: r.x + 1,
                    width: r.width - 1,
                    ..r
                }
            };
            state.panel = Some(inner);
            shell.content.width -= w;
            if narrow {
                shell.content.height = 0;
            }
        }
        // Else a focused rail entry's words: a collapsed one's label, a cut one's whole.
        let tip = tip.or_else(|| rail.tip().map(|words| crate::button::Tip { words, shortcut: None }));
        match (&state.note, tip) {
            (Some(note), _) => (&self.foot.clone().note(note.clone(), NoteTone::Plain)).render(shell.foot, buf),
            (None, Some(tip)) => (&self.foot.clone().tip(Some(tip))).render(shell.foot, buf),
            (None, None) => (&self.foot).render(shell.foot, buf),
        }
        shell.page(look)
    }

    /// The drawer, over what the page drew: call it after the page, before the app's layers.
    pub fn render_drawer(&self, buf: &mut Buffer, state: &mut ShellState) {
        if !(state.drawer && state.narrow) {
            return;
        }
        let rail = self.rail.clone().collapsed(false, false).focused(state.rail_focus);
        let r = ShellLayout::drawer(state.window, rail.width());
        Clear.render(r, buf);
        (&rail).render(r, buf);
        let l = rail.layout(r, 0);
        state.entries = l.entries;
        state.account = l.account;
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
        if let Some(drawer) = self.drawer_at {
            if hit(self.account) {
                return ShellEvent::Account;
            }
            self.drawer = false;
            return match entry {
                Some((g, e)) => ShellEvent::Entry(g, e),
                None if drawer.contains(at) => {
                    self.drawer = true;
                    ShellEvent::Ignored
                }
                None => ShellEvent::Changed,
            };
        }
        if hit(self.collapse) {
            // Expand on a rail that gave way keeps it open; else the control turns it.
            if self.gave_way {
                self.kept_open = true;
            } else {
                self.collapsed = !self.collapsed;
            }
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

    /// The side panel's room, while one shows: the app draws its content there.
    pub fn panel_area(&self) -> Option<Rect> {
        self.panel
    }

    /// Whether the rail collapsed to its icons this frame to give the page room.
    pub fn gave_way(&self) -> bool {
        self.gave_way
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

    /// Whether a press at `at` lands on the open drawer, which stands over the page.
    pub fn covers(&self, at: Position) -> bool {
        self.drawer_at.is_some_and(|r| r.contains(at))
    }
}
